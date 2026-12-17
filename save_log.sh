#!/bin/bash
cd ~/entralith
cargo test --all 2>&1 | tee build.log
echo "---DONE---"
wc -l build.log
grep -c "^error" build.log || true
grep -c "^warning" build.log || true
grep -A 10 "^error" build.log > errors.log
grep -A 5 "^warning" build.log >> errors.log
wc -l errors.log
ls -lh build.log errors.log
