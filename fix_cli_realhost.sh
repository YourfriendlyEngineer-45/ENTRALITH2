#!/bin/bash
set -e
cd ~/entralith
python3 - << 'PY'
from pathlib import Path
import re
p = Path("crates/cli/src/main.rs")
ls = p.read_text().splitlines()
# 1. add Host trait import after first
# entralith_host use block
if "use entralith_host::Host;" not in "\n".join(ls):
    out = []
    done = False
    i = 0
    while i < len(ls):
        ln = ls[i]
        out.append(ln)
        if not done and ln.strip().startswith("use entralith_host"):
            # walk to end of this use, line with ;
            while ";" not in ln and i + 1 < len(ls):
                i += 1
                ln = ls[i]
                out.append(ln)
            out.append("use entralith_host::Host;")
            done = True
        i += 1
    ls = out
t = "\n".join(ls) + "\n"
# 2. RealHost::new needs 2 paths, returns Result
t = re.sub(r"RealHost::new\(\)",
    'RealHost::new("data.db", "audit.log").expect("RealHost")', t)
p.write_text(t)
print("cli fixed")
PY
cargo test -p entralith-host
cargo run -- --help || true
BILL=$(find . -name "*billing*.entl" | head -n 1)
echo "billing: $BILL"
if [ -n "$BILL" ]; then
  echo "=== run 1 ==="
  cargo run -- run "$BILL" || true
  echo "=== run 2 ==="
  cargo run -- run "$BILL" || true
fi
