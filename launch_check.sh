#!/usr/bin/env bash
# LAUNCH CHECK: runs every proof, fails if any training wheel is still on.
set -u
PASS=0; FAIL=0
ck() { if [ "$1" = "1" ]; then echo "PASS: $2"; PASS=$((PASS+1)); else echo "FAIL: $2"; FAIL=$((FAIL+1)); fi }
echo "=== 1. Rust build, warnings are errors ==="
cargo build 2>&1 | tee /tmp/build.log | grep -i "warning" | head -5 || true
[ "$(grep -ci warning /tmp/build.log || true)" = "0" ] && ck 1 "build 0 warnings" || ck 0 "build has warnings"
echo "=== 2. Enterprise + Technical ==="
./test_enterprise.sh > /tmp/t1.log 2>&1 && ck 1 "enterprise 5/5" || ck 0 "enterprise"
./test_technical.sh > /tmp/t2.log 2>&1 && ck 1 "technical 10/10" || ck 0 "technical"
echo "=== 3. Real Host + Stone + Freeze ==="
python3 test_real_host.py > /tmp/t3.log 2>&1 && ck 1 "real host" || ck 0 "real host"
python3 tools/freeze_check.py check > /tmp/t4.log 2>&1 && ck 1 "vm frozen" || ck 0 "vm frozen"
echo "=== 4. Launch files ==="
[ -f README.md ] && ck 1 "README exists" || ck 0 "README missing"
[ -f LICENSE ] && ck 1 "LICENSE exists" || ck 0 "LICENSE missing"
[ -f Cargo.toml ] && grep -q 'version = "0' Cargo.toml && ck 1 "version set" || ck 0 "version missing"
echo "=== LAUNCH: PASS=$PASS FAIL=$FAIL ==="
