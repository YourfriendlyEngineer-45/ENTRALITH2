#!/usr/bin/env bash
set -euo pipefail
if [ ! -f Cargo.toml ]; then echo "ERROR: run from ~/entralith"; exit 1; fi
echo "=== HAPPY: run 1 + run 2 cached ==="
rm -f examples/gpl/internet_checkout.entl.audit.log
cargo run -p entralith-cli -- run examples/gpl/internet_checkout.entl approved
cargo run -p entralith-cli -- run examples/gpl/internet_checkout.entl approved
cat examples/gpl/internet_checkout.entl.audit.log
echo ""
echo "=== FAIL-EXTERNAL then retry ==="
rm -f examples/gpl/internet_checkout.entl.audit.log
cargo run -p entralith-cli -- run examples/gpl/internet_checkout.entl fail-external || true
cat examples/gpl/internet_checkout.entl.audit.log
cargo run -p entralith-cli -- run examples/gpl/internet_checkout.entl approved
cat examples/gpl/internet_checkout.entl.audit.log
echo ""
echo "=== DENIED: no transfer, no external ==="
sed 's/TOKEN-123/DENIED-TOKEN/' examples/gpl/internet_checkout.entl > examples/gpl/internet_denied.entl
rm -f examples/gpl/internet_denied.entl.audit.log
cargo run -p entralith-cli -- run examples/gpl/internet_denied.entl approved
cat examples/gpl/internet_denied.entl.audit.log
echo ""
echo "=== RATE_LIMITED: LIMIT 0 ==="
sed 's/LIMIT = 10/LIMIT = 0/' examples/gpl/internet_checkout.entl > examples/gpl/internet_limited.entl
rm -f examples/gpl/internet_limited.entl.audit.log
cargo run -p entralith-cli -- run examples/gpl/internet_limited.entl approved
cat examples/gpl/internet_limited.entl.audit.log
