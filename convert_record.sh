#!/bin/bash
set -e
cd ~/entralith
SRC=./examples/gpl/technical/usage_to_billing.entl
DST=./examples/gpl/technical/record_to_report.entl
cp "$SRC" "$DST"
python3 - << 'PY'
from pathlib import Path
p = Path("./examples/gpl/technical/record_to_report.entl")
t = p.read_text()
t = t.replace("USAGE_TO_BILLING", "RECORD_TO_REPORT")
t = t.replace("TECH-USAGE", "RECORD-REPORT")
t = t.replace("TECH_USAGE", "RECORD_REPORT")
t = t.replace("BILLING.EXAMPLE.COM/INVOICE",
    "FINANCE.EXAMPLE.COM/CLOSE")
t = t.replace("INVOICE_SENT", "REPORT_POSTED")
t = t.replace("250000", "1000000")
t = t.replace("CUSTOMER-123", "GL-2026")
t = t.replace("REVENUE", "GENERAL_LEDGER")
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
