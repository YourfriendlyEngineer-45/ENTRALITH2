#!/usr/bin/env bash
# fix_gpl2.sh - Fix THIS log: missing-docs + E0432/E0433/E0425/E0282. Also re-applies old fixes.
# No hiding, no allow, no -A, no -W.
set -euo pipefail
cd "$(dirname "$0")"
if [ ! -f Cargo.toml ]; then
  echo "ERROR: run from ~/entralith (Cargo.toml not found here)"
  exit 1
fi

python3 - << 'PYEOF'
import pathlib, sys, re

def read(p):
    return pathlib.Path(p).read_text(encoding="utf-8")
def write(p, t):
    pathlib.Path(p).write_text(t, encoding="utf-8")

# --- 0. Re-apply old fixes (safe if already fixed) ---
p = pathlib.Path("crates/lexer/src/lib.rs")
t = read(p)
variants = ["Domain","Function","Return","Loop","Break","End","True","False","And","Or","Not","Plus","Minus","Star","Slash","Gt","Lt","Gte","Lte","Neq"]
for v in reversed(variants):
    if f"  {v},\n" not in t:
        t = t.replace("  Let,\n", f"  Let,\n  {v},\n", 1)
write(p, t)
print("0a lexer Token enum: ok")

p = pathlib.Path("crates/vm/src/opcode.rs")
t = read(p)
old = "Self::MakeMap(n) => 1 - (i32::from(*n) * 2),"
new = "Self::MakeMap(n) => 1 - ((*n as i32) * 2),"
if old in t:
    write(p, t.replace(old, new, 1))
    print("0b opcode const: fixed")
else:
    print("0b opcode const: already fixed")

p = pathlib.Path("crates/vm/src/effect_vm.rs")
t = read(p)
lines = t.splitlines(keepends=True)
for i, line in enumerate(lines):
    if line == "  value::{Money, Value},\n":
        lines[i] = "  value::Value,\n"
        print("0c effect_vm Money import: fixed")
        break
t = "".join(lines)
t = t.replace("  fn do_ret(&mut self, offset: usize)", "  fn do_ret(&mut self, _offset: usize)")
t = t.replace("  fn do_effect(&mut self, offset: usize,", "  fn do_effect(&mut self, _offset: usize,")
write(p, t)
print("0c effect_vm offset: ok")

# --- 1. LEXER missing-docs for 20 GPL variants ---
p = pathlib.Path("crates/lexer/src/lib.rs")
t = read(p)
docs = {
  "Domain": "DOMAIN keyword.",
  "Function": "FUNCTION keyword.",
  "Return": "RETURN keyword.",
  "Loop": "LOOP keyword.",
  "Break": "BREAK keyword.",
  "End": "END keyword.",
  "True": "TRUE literal.",
  "False": "FALSE literal.",
  "And": "AND operator.",
  "Or": "OR operator.",
  "Not": "NOT operator.",
  "Plus": "+ operator.",
  "Minus": "- operator.",
  "Star": "* operator.",
  "Slash": "/ operator.",
  "Gt": "> operator.",
  "Lt": "< operator.",
  "Gte": ">= operator.",
  "Lte": "<= operator.",
  "Neq": "!= operator.",
}
lines = t.splitlines(keepends=True)
out = []
fixed_docs = 0
for i, line in enumerate(lines):
    stripped = line.strip()
    if stripped in [f"{v}," for v in docs] and stripped[:-1] in docs:
        v = stripped[:-1]
        prev = out[-1] if out else ""
        if not prev.lstrip().startswith("///"):
            out.append(f"  /// {docs[v]}\n")
            fixed_docs += 1
    out.append(line)
if fixed_docs:
    write(p, "".join(out))
    print(f"1 lexer docs: added {fixed_docs} doc comments")
else:
    print("1 lexer docs: already present")

# --- 2. CHECKER import: must have GplExpr, GplProgram, GplStmt ---
p = pathlib.Path("crates/checker/src/lib.rs")
t = read(p)
m = re.search(r"use entralith_ast::\{([^}]*)\};", t)
if not m:
    print("ERROR: checker: no use entralith_ast::{...} found")
    sys.exit(1)
existing = [x.strip() for x in m.group(1).split(",") if x.strip()]
need = ["GplExpr", "GplProgram", "GplStmt"]
added = [x for x in need if x not in existing]
if added:
    new_items = existing + added
    new_line = "use entralith_ast::{" + ", ".join(new_items) + "};"
    t = t[:m.start()] + new_line + t[m.end():]
    print(f"2 checker import: added {added}")
else:
    print("2 checker import: already has Gpl types")
# --- 2b. CHECKER E0282: annotate seen ---
count = t.count("let mut seen = BTreeSet::new();")
if count:
    t = t.replace("let mut seen = BTreeSet::new();", "let mut seen: BTreeSet<String> = BTreeSet::new();")
    print(f"2b checker E0282: annotated {count} seen sets")
write(p, t)

# --- 3. COMPILER Cargo.toml dev-deps: lexer + parser for tests ---
p = pathlib.Path("crates/compiler/Cargo.toml")
t = read(p)
if "[dev-dependencies]" not in t:
    t = t.rstrip() + "\n\n[dev-dependencies]\nentralith-lexer = { path = \"../lexer\" }\nentralith-parser = { path = \"../parser\" }\n"
    write(p, t)
    print("3 compiler Cargo: added dev-deps lexer + parser")
else:
    missing = []
    if "entralith-lexer" not in t:
        missing.append('entralith-lexer = { path = "../lexer" }')
    if "entralith-parser" not in t:
        missing.append('entralith-parser = { path = "../parser" }')
    if missing:
        t = t.rstrip() + "\n" + "\n".join(missing) + "\n"
        write(p, t)
        print(f"3 compiler Cargo: added missing {missing}")
    else:
        print("3 compiler Cargo: dev-deps already present")

# --- 4. HOST Cargo.toml dev-deps: lexer + parser + checker + compiler for tests ---
p = pathlib.Path("crates/host/Cargo.toml")
t = read(p)
need_deps = {
  "entralith-lexer": '../lexer',
  "entralith-parser": '../parser',
  "entralith-checker": '../checker',
  "entralith-compiler": '../compiler',
}
if "[dev-dependencies]" not in t:
    t = t.rstrip() + "\n\n[dev-dependencies]\n"
    for name, path in need_deps.items():
        t += f'{name} = {{ path = "{path}" }}\n'
    write(p, t)
    print("4 host Cargo: added dev-deps lexer + parser + checker + compiler")
else:
    missing = [f'{n} = {{ path = "{pa}" }}' for n, pa in need_deps.items() if n not in t]
    if missing:
        t = t.rstrip() + "\n" + "\n".join(missing) + "\n"
        write(p, t)
        print(f"4 host Cargo: added missing {missing}")
    else:
        print("4 host Cargo: dev-deps already present")

print("DONE. No warnings hidden, no allow added.")
PYEOF

echo "Now run:"
echo "  cargo test --workspace"
