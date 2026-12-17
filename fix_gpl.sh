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
echo "Backup: $FILE.bak"
perl -i -pe 's/let event = audit_for\((.*)in_map,/let event = audit_for($1in_map.clone(),/ if /let event = audit_for/' "$FILE"
echo "Fixed E0382: in_map.clone() on let event lines"
perl -i -pe 's/let mut first_value = None;/let mut first_value: Option<entralith_vm::value::Value>;/ ' "$FILE"
echo "Fixed warning: first_value has no dummy None"
perl -i -pe 's/assert_eq!\(result\.value, result\.value\);/assert!(result.value.is_some());/' "$FILE"
echo "--- verify ---"
grep -n "let event = audit_for" "$FILE" || true
grep -n "first_value" "$FILE" || true
echo "DONE. Run: cargo test --workspace persistence"
