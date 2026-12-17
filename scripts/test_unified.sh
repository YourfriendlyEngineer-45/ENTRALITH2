#!/usr/bin/env bash
set -euo pipefail
if [ ! -f Cargo.toml ]; then echo "ERROR: run from ~/entralith"; exit 1; fi

echo "=== WORKFLOW: examples/release_payment.entl ==="
rm -f examples/release_payment.entl.audit.log
cargo run -p entralith-cli -- run examples/release_payment.entl approved
cargo run -p entralith-cli -- run examples/release_payment.entl approved
cat examples/release_payment.entl.audit.log

echo ""
echo "=== GPL: examples/gpl/release_payment_gpl.entl ==="
rm -f examples/gpl/release_payment_gpl.entl.audit.log
cargo run -p entralith-cli -- run examples/gpl/release_payment_gpl.entl approved
cargo run -p entralith-cli -- run examples/gpl/release_payment_gpl.entl approved
cat examples/gpl/release_payment_gpl.entl.audit.log
