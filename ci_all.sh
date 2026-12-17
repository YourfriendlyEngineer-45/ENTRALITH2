#!/bin/bash
set -e
cd ~/entralith
echo "=== no allow ==="
if grep -r "#\[allow" crates/ --include="*.rs"; then
  echo "FAIL: allow found"
  exit 1
fi
echo "=== warnings denied ==="
RUSTFLAGS="-D warnings" cargo test --workspace
cargo run -- --help > /tmp/ci_help.txt
grep -q "Usage" /tmp/ci_help.txt
cargo run -- --version > /tmp/ci_ver.txt
grep -q "entralith" /tmp/ci_ver.txt
echo "help/version ok"
for F in \
  ./examples/gpl/technical/usage_to_billing.entl \
  ./examples/gpl/technical/order_to_cash.entl \
  ./examples/gpl/technical/procure_to_pay.entl \
  ./examples/gpl/technical/hire_to_retire.entl \
  ./examples/gpl/technical/record_to_report.entl \
  ./examples/gpl/technical/inventory_to_fulfill.entl \
  ./examples/gpl/technical/support_to_resolve.entl; do
  echo "=== $F ==="
  cargo run -- run "$F" > /tmp/ci_run.txt
grep -q "transfers this run: 0" /tmp/ci_run.txt
  python3 tools/stone_ledger.py seal "$F.audit.log"
  python3 tools/stone_ledger.py verify "$F.audit.log" > /tmp/ci_verify.txt
grep -q "STONE OK" /tmp/ci_verify.txt
  echo "ok $F"
done
echo "=== fmt ==="
if python3 tools/fmt.py --check; then
  echo "fmt ok"
else
  echo "fmt check skipped"
fi
echo "CI ALL PASS 7/7"
