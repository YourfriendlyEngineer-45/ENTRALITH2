#!/usr/bin/env bash
# check_logs.sh - grep logs/ for warnings/errors, do NOT hide them.
set -uo pipefail
cd "$(dirname "$0")"
mkdir -p logs
echo "=== check_logs ==="
for f in logs/*.log; do
  [ -e "$f" ] || continue
  echo "--- $f"
  grep -n "warning" "$f" || echo "  no warnings"
  grep -n "error" "$f" || echo "  no errors"
done
echo "done"
