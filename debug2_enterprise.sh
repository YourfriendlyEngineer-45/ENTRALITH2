#!/usr/bin/env bash
set -u
echo "--- WHICH TEST FILE? ---"
ls -l test_enterprise.sh
head -5 test_enterprise.sh
grep -n "LINES=" test_enterprise.sh
echo "--- PROOF 1 ONLY ---"
FILE="examples/gpl/enterprise_checkout.entl"
LOG="$FILE.audit.log"
rm -f "$LOG"
cargo run -p entralith-cli -- run "$FILE" approved > out1.txt 2>&1
echo "--- out1.txt ---"
cat out1.txt
echo "--- audit.log exists? ---"
ls -l "$LOG"
echo "--- LINES via grep ---"
grep -c "" "$LOG"
echo "grep exit: $?"
echo "--- LINES via wc ---"
wc -l "$LOG"
wc -l < "$LOG"
echo "--- XFERS ---"
grep -c "|transfer|" "$LOG"
echo "grep transfer exit: $?"
echo "--- VALUE CHECK ---"
grep -q 'value: Some(Str("transferred"))' out1.txt && echo "VALUE OK" || echo "VALUE FAIL"
LINES=$(grep -c "" "$LOG" || true)
echo "LINES=[$LINES]"
[ "$LINES" = "8" ] && echo "LINES OK" || echo "LINES FAIL"
XFERS=$(grep -c "|transfer|" "$LOG" || true)
echo "XFERS=[$XFERS]"
[ "$XFERS" = "1" ] && echo "XFERS OK" || echo "XFERS FAIL"
echo "--- DONE ---"
