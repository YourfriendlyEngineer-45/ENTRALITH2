#!/bin/bash
set -e
cd ~/entralith
SRC=./examples/gpl/technical/usage_to_billing.entl
DST=./examples/gpl/technical/order_to_cash.entl
cp "$SRC" "$DST"
python3 - << 'PY'
from pathlib import Path
p = Path("./examples/gpl/technical/order_to_cash.entl")
t = p.read_text()
t = t.replace("USAGE_TO_BILLING", "ORDER_TO_CASH")
t = t.replace("TECH-USAGE", "ORDER-CASH")
t = t.replace("TECH_USAGE", "ORDER_CASH")
t = t.replace("BILLING.EXAMPLE.COM/INVOICE",
    "ORDER.EXAMPLE.COM/ORDER")
t = t.replace("INVOICE_SENT", "ORDER_CONFIRMED")
t = t.replace("250000", "500000")
t = t.replace("CUSTOMER-123", "CUSTOMER-456")
p.write_text(t)
print("converted")
PY
echo "=== run 1, should be 1 ==="
cargo run -- run "$DST"
echo "=== run 2, should be 0 ==="
cargo run -- run "$DST"
./run_secure.sh "$DST"
echo "=== all entl ==="
find . -name "*.entl" | head -20
