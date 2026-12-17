#!/usr/bin/env bash
set -u
echo "PWD:"
pwd
echo "--- FILE EXISTS? ---"
ls -l examples/gpl/enterprise_checkout.entl
echo "--- FILE LINES ---"
wc -l examples/gpl/enterprise_checkout.entl
echo "--- FILE CONTENT ---"
cat examples/gpl/enterprise_checkout.entl
echo "--- CHECK ---"
cargo run -p entralith-cli -- check examples/gpl/enterprise_checkout.entl
echo "check exit: $?"
echo "--- COMPILE ---"
cargo run -p entralith-cli -- compile examples/gpl/enterprise_checkout.entl
echo "compile exit: $?"
echo "--- RUN APPROVED ONCE ---"
rm -f examples/gpl/enterprise_checkout.entl.audit.log
cargo run -p entralith-cli -- run examples/gpl/enterprise_checkout.entl approved
echo "run exit: $?"
echo "--- AUDIT LOG ---"
cat examples/gpl/enterprise_checkout.entl.audit.log
echo "--- COUNTS ---"
wc -l examples/gpl/enterprise_checkout.entl.audit.log
grep -c "|transfer|" examples/gpl/enterprise_checkout.entl.audit.log
echo "grep transfer exit: $?"
echo "--- DONE DEBUG ---"
