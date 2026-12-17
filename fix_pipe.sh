#!/bin/bash
set -e
cd ~/entralith
python3 - << 'PY'
from pathlib import Path
for name in ["ci_all.sh", "ci_gate.sh"]:
    p = Path(name)
    if not p.exists():
        continue
    t = p.read_text()
    t = t.replace('cargo run -- --help | grep -q "Usage"',
        'cargo run -- --help > /tmp/ci_help.txt\n'
        'grep -q "Usage" /tmp/ci_help.txt')
    t = t.replace('cargo run -- --version | grep -q "entralith"',
        'cargo run -- --version > /tmp/ci_ver.txt\n'
        'grep -q "entralith" /tmp/ci_ver.txt')
    t = t.replace(
        'cargo run -- run "$F" | grep -q "transfers this run: 0"',
        'cargo run -- run "$F" > /tmp/ci_run.txt\n'
        'grep -q "transfers this run: 0" /tmp/ci_run.txt')
    t = t.replace(
        'python3 tools/stone_ledger.py verify "$F.audit.log" | grep -q "STONE OK"',
        'python3 tools/stone_ledger.py verify "$F.audit.log" > /tmp/ci_verify.txt\n'
        'grep -q "STONE OK" /tmp/ci_verify.txt')
    t = t.replace(
        'python3 tools/stone_ledger.py verify "$A"',
        'python3 tools/stone_ledger.py verify "$A" > /tmp/ci_verify.txt')
    p.write_text(t)
    print("patched", name)
PY
./ci_all.sh
