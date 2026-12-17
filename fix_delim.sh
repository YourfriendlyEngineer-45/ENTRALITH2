#!/bin/bash
set -e
cd ~/entralith
python3 - << 'PY'
from pathlib import Path
p = Path("crates/host/src/real_host.rs")
lines = p.read_text().splitlines()
idx = [i for i, l in enumerate(lines) if l.strip() == "impl RealHost {"]
print("impls:", idx)
if len(idx) >= 2:
    second = idx[1]
    j = second - 1
    while j >= 0 and lines[j].strip() == "":
        j -= 1
    if lines[j] != "}":
        lines.insert(second, "}")
        print("inserted } before second impl")
    else:
        print("already fixed")
p.write_text("\n".join(lines) + "\n")
PY
cargo test -p entralith-host 2>&1 | tail -n 40
