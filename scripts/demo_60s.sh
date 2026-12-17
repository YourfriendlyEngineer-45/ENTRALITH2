#!/usr/bin/env bash
# 60-SECOND DEMO: one enterprise + one technical, same VM.
set -u
echo "=== ENTRALITH 60s DEMO ==="
echo "--- 1. Enterprise: release payment ---"
cargo run -p entralith-cli -- run examples/gpl/enterprise_checkout.entl approved 2>&1 | grep -E "value:|transfers this run|audit after"
echo "--- 2. Technical: usage to billing ---"
cargo run -p entralith-cli -- run examples/gpl/technical/usage_to_billing.entl approved 2>&1 | grep -E "value:|transfers this run|audit after"
echo "--- 3. Fail-closed: external fails, no transfer ---"
cargo run -p entralith-cli -- run examples/gpl/technical/usage_to_billing.entl fail-external 2>&1 | grep -E "value:|transfers this run|error:"
echo "DEMO DONE: Spec = Code = Audit. Check the .audit.log files."
