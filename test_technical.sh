#!/usr/bin/env bash
# TECHNICAL PROOF: 7 workflows, same VM, same audit.
set -u
PASS=0
FAIL=0
ok() {
  if [ "$1" = "1" ]; then
    echo "PASS: $2"
    PASS=$((PASS + 1))
  else
    echo "FAIL: $2"
    FAIL=$((FAIL + 1))
  fi
}
run_one() {
  F=$1; M=$2; W_L=$3; W_X=$4; W_V=$5; L=$6
  LOG="$F.audit.log"
  rm -f "$LOG"
  OUT="out_tech_$(basename "$F" .entl).txt"
  cargo run -p entralith-cli -- run "$F" "$M" > "$OUT" 2>&1 || true
  cat "$OUT"
  LINES=$(grep -c "" "$LOG" || true)
  XFERS=$(grep -c "|transfer|" "$LOG" || true)
  OK=1
  grep -q "$W_V" "$OUT" || OK=0
  [ "$LINES" = "$W_L" ] || OK=0
  [ "$XFERS" = "$W_X" ] || OK=0
  echo "  got LINES=$LINES XFERS=$XFERS"
  ok "$OK" "$L"
}
run_one examples/gpl/technical/usage_to_billing.entl approved 8 1 'value: Some(Str("transferred"))' "1 usage approved 8/1"
run_one examples/gpl/technical/signup_to_scale.entl approved 8 0 'value: Some(Str("SCALED"))' "2 signup approved 8/0"
run_one examples/gpl/technical/code_to_deploy.entl approved 7 0 'value: Some(Str("DEPLOYED"))' "3 deploy approved 7/0"
run_one examples/gpl/technical/trial_to_paid.entl approved 8 1 'value: Some(Str("transferred"))' "4 trial approved 8/1"
run_one examples/gpl/technical/key_to_quota.entl approved 8 0 'value: Some(Str("QUOTA_OK"))' "5 key approved 8/0"
run_one examples/gpl/technical/incident_to_resolution.entl approved 7 0 'value: Some(Str("RESOLVED"))' "6 incident approved 7/0"
run_one examples/gpl/technical/build_to_cash.entl approved 8 1 'value: Some(Str("transferred"))' "7 build approved 8/1"
run_one examples/gpl/technical/usage_to_billing.entl fail-external 5 0 'E_EXTERNAL_FAILED' "8 usage fail-external 5/0"
run_one examples/gpl/technical/trial_to_paid.entl rejected 2 0 'value: Some(Str("REJECTED"))' "9 trial rejected 2/0"
echo "=== PROOF 10: DOUBLE RUN ==="
F=examples/gpl/technical/usage_to_billing.entl
LOG="$F.audit.log"
rm -f "$LOG"
cargo run -p entralith-cli -- run "$F" approved > out_tech_double1.txt 2>&1 || true
cargo run -p entralith-cli -- run "$F" approved > out_tech_double2.txt 2>&1 || true
cat out_tech_double2.txt
LINES=$(grep -c "" "$LOG" || true)
XFERS=$(grep -c "|transfer|" "$LOG" || true)
OK=1
grep -q 'transfers this run: 0' out_tech_double2.txt || OK=0
[ "$LINES" = "8" ] || OK=0
[ "$XFERS" = "1" ] || OK=0
echo "  got LINES=$LINES XFERS=$XFERS"
ok "$OK" "10 double run still 8/1"
echo "=== RESULT: PASS=$PASS FAIL=$FAIL ==="
if [ "$FAIL" -gt 0 ]; then exit 1; fi
