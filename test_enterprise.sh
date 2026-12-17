#!/usr/bin/env bash
# ENTERPRISE PROOF V2: short lines, prints why it fails.
# Run from ~/entralith: ./test_enterprise.sh
set -u
FILE="examples/gpl/enterprise_checkout.entl"
LOG="$FILE.audit.log"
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
show() {
  echo "  got LINES=$1 XFERS=$2"
  grep "value:" "$3" || echo "  no value line"
  grep "transfers this run" "$3" || true
  grep "error:" "$3" || true
}
echo "=== PROOF 1: APPROVED ==="
rm -f "$LOG"
cargo run -p entralith-cli -- run "$FILE" approved > out1.txt 2>&1
cat out1.txt
LINES=$(grep -c "" "$LOG" || true)
XFERS=$(grep -c "|transfer|" "$LOG" || true)
OK=1
grep -q 'value: Some(Str("transferred"))' out1.txt || OK=0
[ "$LINES" = "8" ] || OK=0
[ "$XFERS" = "1" ] || OK=0
show "$LINES" "$XFERS" out1.txt
ok "$OK" "1 approved = 8 events, 1 transfer"
echo ""
echo "=== PROOF 2: REJECTED ==="
rm -f "$LOG"
cargo run -p entralith-cli -- run "$FILE" rejected > out2.txt 2>&1
cat out2.txt
LINES=$(grep -c "" "$LOG" || true)
XFERS=$(grep -c "|transfer|" "$LOG" || true)
OK=1
grep -q 'value: Some(Str("REJECTED"))' out2.txt || OK=0
[ "$LINES" = "2" ] || OK=0
[ "$XFERS" = "0" ] || OK=0
grep -q "|call_external|" "$LOG" && OK=0
grep -q "|record|" "$LOG" && OK=0
show "$LINES" "$XFERS" out2.txt
ok "$OK" "2 rejected = 2 events, 0 transfers"
echo ""
echo "=== PROOF 3: EXPIRED ==="
rm -f "$LOG"
cargo run -p entralith-cli -- run "$FILE" expired > out3.txt 2>&1
cat out3.txt
LINES=$(grep -c "" "$LOG" || true)
XFERS=$(grep -c "|transfer|" "$LOG" || true)
OK=1
grep -q 'value: Some(Str("REJECTED"))' out3.txt || OK=0
[ "$LINES" = "2" ] || OK=0
[ "$XFERS" = "0" ] || OK=0
show "$LINES" "$XFERS" out3.txt
ok "$OK" "3 expired = 2 events, 0 transfers"
echo ""
echo "=== PROOF 4: FAIL-EXTERNAL ==="
rm -f "$LOG"
cargo run -p entralith-cli -- run "$FILE" fail-external > out4.txt 2>&1 || true
cat out4.txt
LINES=$(grep -c "" "$LOG" || true)
XFERS=$(grep -c "|transfer|" "$LOG" || true)
OK=1
grep -q "E_EXTERNAL_FAILED" out4.txt || OK=0
[ "$LINES" = "5" ] || OK=0
[ "$XFERS" = "0" ] || OK=0
grep -q "E_EXTERNAL_FAILED" "$LOG" || OK=0
show "$LINES" "$XFERS" out4.txt
ok "$OK" "4 fail-external = 5 events, 0 transfers"
echo ""
echo "=== PROOF 5: DOUBLE RUN ==="
rm -f "$LOG"
cargo run -p entralith-cli -- run "$FILE" approved > out5a.txt 2>&1
cargo run -p entralith-cli -- run "$FILE" approved > out5b.txt 2>&1
cat out5b.txt
LINES=$(grep -c "" "$LOG" || true)
XFERS=$(grep -c "|transfer|" "$LOG" || true)
OK=1
grep -q "transfers this run: 0" out5b.txt || OK=0
[ "$LINES" = "8" ] || OK=0
[ "$XFERS" = "1" ] || OK=0
show "$LINES" "$XFERS" out5b.txt
ok "$OK" "5 double run = still 8 events, 1 transfer"
echo ""
echo "=== RESULT: PASS=$PASS FAIL=$FAIL ==="
if [ "$FAIL" -gt 0 ]; then exit 1; fi
