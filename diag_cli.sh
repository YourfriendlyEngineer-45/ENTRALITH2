#!/bin/bash
set -e
cd ~/entralith
echo "=== entl files ==="
find . -name "*.entl" | head -20
echo "=== cli help ==="
cargo run -- --help || true
echo "=== run help ==="
cargo run -- run --help || true
BILL=$(find . -name "*.entl" | grep -i bill | head -n 1)
if [ -z "$BILL" ]; then
  BILL=$(find . -name "*.entl" | head -n 1)
fi
echo "using: $BILL"
cargo run -- run "$BILL" || true
