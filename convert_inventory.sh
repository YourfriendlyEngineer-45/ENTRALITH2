#!/bin/bash
set -e
cd ~/entralith
SRC=./examples/gpl/technical/usage_to_billing.entl
DST=./examples/gpl/technical/inventory_to_fulfill.entl
cp "$SRC" "$DST"
python3 - << 'PY'
from pathlib import Path
p = Path("./examples/gpl/technical/inventory_to_fulfill.entl")
t = p.read_text()
t = t.replace("USAGE_TO_BILLING", "INVENTORY_TO_FULFILL")
t = t.replace("TECH-USAGE", "INVENTORY-FULFILL")
t = t.replace("TECH_USAGE", "INVENTORY_FULFILL")
t = t.replace("BILLING.EXAMPLE.COM/INVOICE",
    "WAREHOUSE.EXAMPLE.COM/SHIP")
t = t.replace("INVOICE_SENT", "ORDER_SHIPPED")
t = t.replace("250000", "150000")
t = t.replace("CUSTOMER-123", "CUSTOMER-789")
t = t.replace("REVENUE", "INVENTORY")
t = t.replace("FINANCE_APPROVER", "OPS_APPROVER")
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
