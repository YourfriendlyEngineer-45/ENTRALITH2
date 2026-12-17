#!/usr/bin/env bash
set -euo pipefail
if [ ! -f Cargo.toml ]; then
  echo "ERROR: run from ~/entralith"
  exit 1
fi
FILE="crates/host/src/gpl.rs"
if [ ! -f "$FILE" ]; then
  echo "ERROR: $FILE missing"
  exit 1
fi
cp "$FILE" "$FILE.bak"
perl -i -pe 's/let mut first_value:/let first_value:/' "$FILE"
echo "--- verify ---"
grep -n "first_value" "$FILE" || true
echo "DONE. Run: cargo test --workspace persistence"
