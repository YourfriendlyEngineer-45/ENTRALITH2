#!/bin/bash
set -e
cd ~/entralith
D=demo_takeover
rm -rf $D
mkdir -p $D
cp examples/gpl/technical/usage_to_billing.entl $D/
cd $D
echo "=== run 1, should be 1 ==="
cargo run --manifest-path ../Cargo.toml -- run usage_to_billing.entl
echo "=== run 2, should be 0 ==="
cargo run --manifest-path ../Cargo.toml -- run usage_to_billing.entl
echo "=== seal ==="
python3 ../tools/stone_ledger.py seal usage_to_billing.entl.audit.log
echo "=== tamper ==="
cp usage_to_billing.entl.audit.log usage_to_billing.entl.audit.log.bak
sed -i 's/transferred/tampered/' usage_to_billing.entl.audit.log
python3 ../tools/stone_ledger.py verify usage_to_billing.entl.audit.log || true
echo "=== restore ==="
cp usage_to_billing.entl.audit.log.bak usage_to_billing.entl.audit.log
python3 ../tools/stone_ledger.py verify usage_to_billing.entl.audit.log
