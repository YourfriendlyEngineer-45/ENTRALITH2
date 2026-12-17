#!/usr/bin/env bash
# ENTRALITH - run all 8 commands, one log file per command.
# Warnings are NOT hidden: no --quiet, no 2>/dev/null, no grep -v warning,
# no RUSTFLAGS="-Awarnings", no --cap-lints allow. Both stdout and stderr
# go to each log file (cargo warnings go to stderr, so 2>&1 is required).
# The script keeps going even if one command fails (no set -e), so you
# get all 8 logs in one run. Exit code is non-zero if any command failed.
#
# Usage:
#   ./run_all.sh
#   bash run_all.sh
# Logs:
#   logs/01_cargo_test_workspace.log
#   logs/02_lead_to_cash_approved.log
#   logs/03_procure_to_pay_approved.log
#   logs/04_plan_to_fulfill_approved.log
#   logs/05_plan_to_fulfill_fail_reserve.log
#   logs/06_plan_to_fulfill_rejected.log
#   logs/summary.txt

set -uo pipefail
cd "$(dirname "$0")"

mkdir -p logs

# Keep logs readable, do NOT hide warnings.
export CARGO_TERM_COLOR=never
export RUST_BACKTRACE=1

# Track failures without stopping early.
OVERALL_STATUS=0

# Helper: print counts for one log without hiding anything.
# grep returns 1 when no match, so || true keeps the script alive.
summarize_log() {
  local label="$1"
  local log="$2"
  local status="$3"
  local warnings errors
  warnings=$(grep -c "^warning" "$log" || true)
  errors=$(grep -c "^error" "$log" || true)
  # Also count cargo's "warning:" and "error:" with leading spaces / prefixes.
  # This is only for the summary line - the full log still has everything.
  if [ "$warnings" = "0" ]; then
    warnings=$(grep -c "warning:" "$log" || true)
  fi
  if [ "$errors" = "0" ]; then
    errors=$(grep -c "error:" "$log" || true)
  fi
  printf "%-28s exit=%s warnings=%s errors=%s  %s\n" "$label" "$status" "$warnings" "$errors" "$log"
}

echo "=== ENTRALITH run_all.sh ==="
echo "Logs go to ./logs/, one file per command."
echo "Warnings are NOT hidden - check each log for warning: / error:"
echo ""

# --- 1. cargo test --workspace ---
echo "=== [1/8] cargo test --workspace ==="
echo "Log: logs/01_cargo_test_workspace.log"
cargo test --workspace 2>&1 | tee logs/01_cargo_test_workspace.log
STATUS_1="${PIPESTATUS[0]}"
summarize_log "cargo test --workspace" "logs/01_cargo_test_workspace.log" "$STATUS_1"
if [ "$STATUS_1" -ne 0 ]; then OVERALL_STATUS=1; fi
echo ""

# --- 2. lead_to_cash approved ---
echo "=== [2/8] cargo run -p entralith-cli -- run-file examples/workflows/lead_to_cash.entl approved ==="
echo "Log: logs/02_lead_to_cash_approved.log"
cargo run -p entralith-cli -- run-file examples/workflows/lead_to_cash.entl approved 2>&1 | tee logs/02_lead_to_cash_approved.log
STATUS_2="${PIPESTATUS[0]}"
summarize_log "lead_to_cash approved" "logs/02_lead_to_cash_approved.log" "$STATUS_2"
if [ "$STATUS_2" -ne 0 ]; then OVERALL_STATUS=1; fi
echo ""

# --- 3. procure_to_pay approved ---
echo "=== [3/8] cargo run -p entralith-cli -- run-file examples/workflows/procure_to_pay.entl approved ==="
echo "Log: logs/03_procure_to_pay_approved.log"
cargo run -p entralith-cli -- run-file examples/workflows/procure_to_pay.entl approved 2>&1 | tee logs/03_procure_to_pay_approved.log
STATUS_3="${PIPESTATUS[0]}"
summarize_log "procure_to_pay approved" "logs/03_procure_to_pay_approved.log" "$STATUS_3"
if [ "$STATUS_3" -ne 0 ]; then OVERALL_STATUS=1; fi
echo ""

# --- 4. plan_to_fulfill approved ---
echo "=== [4/8] cargo run -p entralith-cli -- run-file examples/workflows/plan_to_fulfill.entl approved ==="
echo "Log: logs/04_plan_to_fulfill_approved.log"
cargo run -p entralith-cli -- run-file examples/workflows/plan_to_fulfill.entl approved 2>&1 | tee logs/04_plan_to_fulfill_approved.log
STATUS_4="${PIPESTATUS[0]}"
summarize_log "plan_to_fulfill approved" "logs/04_plan_to_fulfill_approved.log" "$STATUS_4"
if [ "$STATUS_4" -ne 0 ]; then OVERALL_STATUS=1; fi
echo ""

# --- 5. plan_to_fulfill fail-reserve ---
echo "=== [5/8] cargo run -p entralith-cli -- run-file examples/workflows/plan_to_fulfill.entl fail-reserve ==="
echo "Log: logs/05_plan_to_fulfill_fail_reserve.log"
cargo run -p entralith-cli -- run-file examples/workflows/plan_to_fulfill.entl fail-reserve 2>&1 | tee logs/05_plan_to_fulfill_fail_reserve.log
STATUS_5="${PIPESTATUS[0]}"
summarize_log "plan_to_fulfill fail-reserve" "logs/05_plan_to_fulfill_fail_reserve.log" "$STATUS_5"
if [ "$STATUS_5" -ne 0 ]; then OVERALL_STATUS=1; fi
echo ""

# --- 6. plan_to_fulfill rejected ---
echo "=== [6/8] cargo run -p entralith-cli -- run-file examples/workflows/plan_to_fulfill.entl rejected ==="
echo "Log: logs/06_plan_to_fulfill_rejected.log"
cargo run -p entralith-cli -- run-file examples/workflows/plan_to_fulfill.entl rejected 2>&1 | tee logs/06_plan_to_fulfill_rejected.log
STATUS_6="${PIPESTATUS[0]}"
summarize_log "plan_to_fulfill rejected" "logs/06_plan_to_fulfill_rejected.log" "$STATUS_6"
if [ "$STATUS_6" -ne 0 ]; then OVERALL_STATUS=1; fi
echo ""

# --- 7. GPL calc_tax (pure, no effects) ---
echo "=== [7/8] cargo run -p entralith-cli -- run-gpl examples/gpl/calc_tax.entl approved ==="
echo "Log: logs/07_gpl_calc_tax.log"
cargo run -p entralith-cli -- run-gpl examples/gpl/calc_tax.entl approved 2>&1 | tee logs/07_gpl_calc_tax.log
STATUS_7="${PIPESTATUS[0]}"
summarize_log "gpl calc_tax" "logs/07_gpl_calc_tax.log" "$STATUS_7"
if [ "$STATUS_7" -ne 0 ]; then OVERALL_STATUS=1; fi
echo ""

# --- 8. GPL release_payment_gpl approved ---
echo "=== [8/8] cargo run -p entralith-cli -- run-gpl examples/gpl/release_payment_gpl.entl approved ==="
echo "Log: logs/08_gpl_release_payment_approved.log"
cargo run -p entralith-cli -- run-gpl examples/gpl/release_payment_gpl.entl approved 2>&1 | tee logs/08_gpl_release_payment_approved.log
STATUS_8="${PIPESTATUS[0]}"
summarize_log "gpl release_payment approved" "logs/08_gpl_release_payment_approved.log" "$STATUS_8"
if [ "$STATUS_8" -ne 0 ]; then OVERALL_STATUS=1; fi
echo ""

# --- Summary file (also printed, not instead of logs) ---
{
  echo "ENTRALITH run_all.sh summary"
  echo "Generated: $(date -u +"%Y-%m-%dT%H:%M:%SZ" 2>/dev/null || date)"
  echo ""
  summarize_log "cargo test --workspace" "logs/01_cargo_test_workspace.log" "$STATUS_1"
  summarize_log "lead_to_cash approved" "logs/02_lead_to_cash_approved.log" "$STATUS_2"
  summarize_log "procure_to_pay approved" "logs/03_procure_to_pay_approved.log" "$STATUS_3"
  summarize_log "plan_to_fulfill approved" "logs/04_plan_to_fulfill_approved.log" "$STATUS_4"
  summarize_log "plan_to_fulfill fail-reserve" "logs/05_plan_to_fulfill_fail_reserve.log" "$STATUS_5"
  summarize_log "plan_to_fulfill rejected" "logs/06_plan_to_fulfill_rejected.log" "$STATUS_6"
  summarize_log "gpl calc_tax" "logs/07_gpl_calc_tax.log" "$STATUS_7"
  summarize_log "gpl release_payment approved" "logs/08_gpl_release_payment_approved.log" "$STATUS_8"
  echo ""
  if [ "$OVERALL_STATUS" -eq 0 ]; then
    echo "OVERALL: PASS - all 8 commands exited 0"
  else
    echo "OVERALL: FAIL - at least one command exited non-zero, see its log above"
  fi
  echo ""
  echo "To see warnings in a log: grep -n "warning" logs/01_cargo_test_workspace.log"
  echo "To see errors in a log:   grep -n "error" logs/01_cargo_test_workspace.log"
} | tee logs/summary.txt

exit "$OVERALL_STATUS"

