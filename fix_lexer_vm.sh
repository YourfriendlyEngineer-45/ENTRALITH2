#!/usr/bin/env bash
# fix_lexer_vm.sh - Fix GPL build errors + warnings. No hiding, no allow, no -A.
set -euo pipefail
cd "$(dirname "$0")"
if [ ! -f Cargo.toml ]; then
  echo "ERROR: run from ~/entralith (Cargo.toml not found here)"
  exit 1
fi

python3 - << 'PYEOF'
import pathlib, sys

def read(p):
    return pathlib.Path(p).read_text(encoding="utf-8")
def write(p, t):
    pathlib.Path(p).write_text(t, encoding="utf-8")

# --- 1. LEXER Token enum ---
p = pathlib.Path("crates/lexer/src/lib.rs")
t = read(p)
variants = ["Domain","Function","Return","Loop","Break","End","True","False","And","Or","Not","Plus","Minus","Star","Slash","Gt","Lt","Gte","Lte","Neq"]
missing = [v for v in variants if f"  {v},\n" not in t]
if missing:
    print(f"lexer: adding missing Token variants: {missing}")
    for v in reversed(variants):
        if f"  {v},\n" not in t:
            if "  Let,\n" not in t:
                print("ERROR: lexer: '  Let,' anchor not found")
                sys.exit(1)
            t = t.replace("  Let,\n", f"  Let,\n  {v},\n", 1)
    write(p, t)
    print("lexer: patched Token enum")
else:
    print("lexer: Token enum already has all GPL variants, skip")

# --- 2. OPCODE const fn ---
p = pathlib.Path("crates/vm/src/opcode.rs")
t = read(p)
old = "Self::MakeMap(n) => 1 - (i32::from(*n) * 2),"
new = "Self::MakeMap(n) => 1 - ((*n as i32) * 2),"
if old in t:
    write(p, t.replace(old, new, 1))
    print("opcode: fixed i32::from in const fn -> *n as i32")
elif new in t:
    print("opcode: already fixed, skip")
else:
    print("ERROR: opcode: MakeMap line not found")
    sys.exit(1)

# --- 3a. EFFECT_VM unused Money import ---
# Top import is exactly 2 spaces. Test import is 4 spaces - must NOT touch it, tests use Money.
p = pathlib.Path("crates/vm/src/effect_vm.rs")
t = read(p)
lines = t.splitlines(keepends=True)
fixed = False
for i, line in enumerate(lines):
    if line == "  value::{Money, Value},\n":
        lines[i] = "  value::Value,\n"
        fixed = True
        print("effect_vm: removed unused Money import (top only, tests untouched)")
        break
if not fixed:
    if "  value::Value,\n" in lines:
        print("effect_vm: Money import already fixed, skip")
    else:
        print("WARN: effect_vm: top Money import line not found, continuing")
t = "".join(lines)

# --- 3b. EFFECT_VM unused offset in do_ret / do_effect ---
replacements = [
    ("  fn do_ret(&mut self, offset: usize)", "  fn do_ret(&mut self, _offset: usize)"),
    ("  fn do_effect(&mut self, offset: usize,", "  fn do_effect(&mut self, _offset: usize,"),
]
for old2, new2 in replacements:
    if old2 in t:
        t = t.replace(old2, new2, 1)
        print(f"effect_vm: fixed unused offset: {old2.strip()[:40]}")
    elif new2 in t:
        print(f"effect_vm: already fixed: {new2.strip()[:40]}")
    else:
        print(f"WARN: effect_vm: not found: {old2}")
write(p, t)
print("DONE. No warnings hidden, no allow added.")
PYEOF

echo "Now run:"
echo "  cargo test --workspace"
