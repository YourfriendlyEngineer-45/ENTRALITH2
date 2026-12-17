#!/bin/bash
set -e
cd ~/entralith
SRC=./examples/gpl/technical/usage_to_billing.entl
DST=./examples/gpl/technical/hire_to_retire.entl
cp "$SRC" "$DST"
python3 - << 'PY'
from pathlib import Path
p = Path("./examples/gpl/technical/hire_to_retire.entl")
t = p.read_text()
t = t.replace("USAGE_TO_BILLING", "HIRE_TO_RETIRE")
t = t.replace("TECH-USAGE", "HIRE-RETIRE")
t = t.replace("TECH_USAGE", "HIRE_RETIRE")
t = t.replace("BILLING.EXAMPLE.COM/INVOICE",
    "HR.EXAMPLE.COM/EMPLOYEE")
t = t.replace("INVOICE_SENT", "EMPLOYEE_ONBOARDED")
t = t.replace("250000", "300000")
t = t.replace("CUSTOMER-123", "EMPLOYEE-001")
t = t.replace("REVENUE", "PAYROLL")
t = t.replace("FINANCE_APPROVER", "HR_APPROVER")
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
