#!/bin/bash
set -e
cd ~/entralith
SRC=./examples/gpl/technical/usage_to_billing.entl
DST=./examples/gpl/technical/procure_to_pay.entl
cp "$SRC" "$DST"
python3 - << 'PY'
from pathlib import Path
p = Path("./examples/gpl/technical/procure_to_pay.entl")
t = p.read_text()
t = t.replace("USAGE_TO_BILLING", "PROCURE_TO_PAY")
t = t.replace("TECH-USAGE", "PROCURE-PAY")
t = t.replace("TECH_USAGE", "PROCURE_PAY")
t = t.replace("BILLING.EXAMPLE.COM/INVOICE",
    "PROCURE.EXAMPLE.COM/PO")
t = t.replace("INVOICE_SENT", "PO_CONFIRMED")
t = t.replace("250000", "750000")
t = t.replace("CUSTOMER-123", "VENDOR-789")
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
