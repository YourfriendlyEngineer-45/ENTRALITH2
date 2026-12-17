#!/bin/bash
set -e
cd ~/entralith
SRC=./examples/gpl/technical/usage_to_billing.entl
DST=./examples/gpl/technical/support_to_resolve.entl
cp "$SRC" "$DST"
python3 - << 'PY'
from pathlib import Path
p = Path("./examples/gpl/technical/support_to_resolve.entl")
t = p.read_text()
t = t.replace("USAGE_TO_BILLING", "SUPPORT_TO_RESOLVE")
t = t.replace("TECH-USAGE", "SUPPORT-RESOLVE")
t = t.replace("TECH_USAGE", "SUPPORT_RESOLVE")
t = t.replace("BILLING.EXAMPLE.COM/INVOICE",
    "SUPPORT.EXAMPLE.COM/TICKET")
t = t.replace("INVOICE_SENT", "TICKET_RESOLVED")
t = t.replace("250000", "50000")
t = t.replace("CUSTOMER-123", "CUSTOMER-321")
t = t.replace("REVENUE", "SUPPORT")
t = t.replace("FINANCE_APPROVER", "SUPPORT_APPROVER")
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
