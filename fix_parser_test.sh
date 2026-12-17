#!/usr/bin/env bash
# fix_parser_test.sh - Fix parses_gpl_if_loop_money: test expected 3, parser correctly returns 4.
# Body is: 1 LET TOTAL + 1 IF + 1 LOOP + 1 RETURN = 4. Test miscounted, parser is right.
# No hiding, no allow, no -A. Only fixes the wrong assertion inside that one test.
set -euo pipefail
cd "$(dirname "$0")"
if [ ! -f Cargo.toml ]; then
  echo "ERROR: run from ~/entralith (Cargo.toml not found here)"
  exit 1
fi

python3 - << 'PYEOF'
import pathlib, sys
p = pathlib.Path("crates/parser/src/lib.rs")
t = p.read_text(encoding="utf-8")
marker = "fn parses_gpl_if_loop_money()"
idx = t.find(marker)
if idx < 0:
    print("ERROR: parses_gpl_if_loop_money not found")
    sys.exit(1)
# Only look inside THIS one test (up to its closing brace) so other tests with len 3 are untouched.
head = t[:idx]
tail = t[idx:]
end = tail.find("\n  }\n")
if end < 0:
    print("ERROR: end of parses_gpl_if_loop_money not found")
    sys.exit(1)
chunk = tail[:end]
old = "assert_eq!(prog.body.len(), 3);"
new = "assert_eq!(prog.body.len(), 4); // LET TOTAL + IF + LOOP + RETURN = 4"
if old in chunk:
    chunk = chunk.replace(old, new, 1)
    t = head + chunk + tail[end:]
    p.write_text(t, encoding="utf-8")
    print("parser test: fixed parses_gpl_if_loop_money 3 -> 4")
elif new.split(" //")[0] in chunk:
    print("parser test: already fixed, skip")
else:
    print("ERROR: assert not found inside parses_gpl_if_loop_money")
    print(chunk)
    sys.exit(1)
print("DONE. Parser was right, test miscounted.")
PYEOF

echo "Now run:"
echo "  cargo test --workspace parses_gpl_if_loop_money"
