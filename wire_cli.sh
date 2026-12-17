#!/bin/bash
set -e
cd ~/entralith
echo "=== CLI files ==="
find crates -name main.rs | head -20
find crates -path "*bin/*.rs" | head -20
echo "=== RealHost new ==="
grep -n "pub fn new" crates/host/src/real_host.rs | head
python3 - << 'PY'
from pathlib import Path
p = Path("crates/host/src/lib.rs")
t = p.read_text()
if "RealHost" not in t:
    t = t.replace("pub mod real_host;",
        "pub mod real_host;\npub use real_host::RealHost;")
    p.write_text(t)
    print("export RealHost")
cands = list(Path("crates").rglob("*.rs"))
if Path("src").exists():
    cands += list(Path("src").rglob("*.rs"))
for fp in cands:
    s = str(fp)
    if "cli" not in s and "bin" not in s:
        if "main.rs" not in s:
            continue
    txt = fp.read_text()
    if "FakeHost" not in txt:
        continue
    fp.write_text(txt.replace("FakeHost", "RealHost"))
    print("wired", fp)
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
