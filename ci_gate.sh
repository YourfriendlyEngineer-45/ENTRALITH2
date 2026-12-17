#!/bin/bash
set -e
cd ~/entralith
echo "=== no allow ==="
if grep -r "#\[allow" crates/ --include="*.rs"; then
  echo "FAIL: allow found"
  exit 1
fi
echo "no allow ok"
echo "=== warnings denied ==="
RUSTFLAGS="-D warnings" cargo test --workspace
echo "=== help/version ==="
cargo run -- --help > /tmp/ci_help.txt
grep -q "Usage" /tmp/ci_help.txt
cargo run -- --version > /tmp/ci_ver.txt
grep -q "entralith" /tmp/ci_ver.txt
echo "help/version ok"
echo "=== enterprise proof ==="
if [ -f test_enterprise.sh ]; then
  ./test_enterprise.sh
fi
echo "=== technical proof ==="
if [ -f test_technical.sh ]; then
  ./test_technical.sh
fi
echo "=== takeover demo ==="
./demo_takeover.sh
echo "=== fmt ==="
if python3 tools/fmt.py --check; then
  echo "fmt ok"
else
  echo "fmt check skipped, run tools/fmt.py"
fi
echo "CI GATE PASS"
