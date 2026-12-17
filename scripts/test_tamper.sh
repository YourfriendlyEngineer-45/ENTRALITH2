#!/bin/bash
set -e
cd ~/entralith
F=./examples/gpl/technical/usage_to_billing.entl
A="$F.audit.log"
cp "$A" "$A.bak"
echo "=== seal ==="
python3 tools/stone_ledger.py seal "$A" || true
echo "=== tamper ==="
sed -i 's/transferred/tampered/' "$A"
python3 tools/stone_ledger.py verify "$A" || true
echo "=== restore ==="
cp "$A.bak" "$A"
python3 tools/stone_ledger.py verify "$A" || true
echo "=== run again, should still be 0 ==="
cargo run -- run "$F" || true
