#!/bin/sh
# M6: 8080EXM.COM prints "PASS! crc is:<hex>" lines and ends "Tests complete",
# finishing in minutes not hours (GOAL.md, ACCEPTANCE.md M6). Release build
# only. Fixture: 8080EXM.COM from REFERENCES.md.
# Evidence: .git/openloop-evidence/m06.txt.
set -u
. "$(dirname "$0")/lib.sh"
MILE=m06
com=$(fetch_fixture 8080EXM.COM https://altairclone.com/downloads/cpu_tests/8080EXM.COM) \
	|| fail "could not fetch 8080EXM.COM from REFERENCES.md URL"
log=$(evidence_file m06.txt)
t0=$(date +%s)
run_cli cpm "$com" >"$log" 2>&1
rc=$?
t1=$(date +%s)
elapsed=$((t1 - t0))
[ "$rc" -eq 0 ] || fail "exit $rc (see $log)"
npass=$(grep -c 'PASS! crc is:' "$log")
[ "$npass" -ge 1 ] || fail "no 'PASS! crc is:' lines (see $log)"
grep -q 'ERROR' "$log" && fail "output contains an ERROR line (see $log)"
last=$(awk 'NF' "$log" | tail -1)
case $last in
*"Tests complete"*) ;;
*) fail "last line is '$last', want it to end 'Tests complete' (see $log)" ;;
esac
[ "$elapsed" -lt 1800 ] || fail "took ${elapsed}s, 'minutes not hours' (see $log)"
echo "run: $npass PASS lines, ${elapsed}s" >>"$log"
# Counter clause (GOAL.md success criteria #1/#2): the runner's instruction/
# cycle counters must report the reference's exact counts. The integration
# tests run TST8080/8080PRE from fixtures/ and assert 651/4924 and 1061/7817.
com1=$(fetch_fixture TST8080.COM https://altairclone.com/downloads/cpu_tests/TST8080.COM) \
	|| fail "could not fetch TST8080.COM from REFERENCES.md URL"
com2=$(fetch_fixture 8080PRE.COM https://altairclone.com/downloads/cpu_tests/8080PRE.COM) \
	|| fail "could not fetch 8080PRE.COM from REFERENCES.md URL"
( cd "$REPO_DIR" && cargo test -q -p i8080-cli --test m6_counts ) >>"$log" 2>&1 \
	|| fail "m6_counts integration test failed (see $log)"
grep -q "2 passed" "$log" || fail "m6_counts tests did not run (skipped? see $log)"
pass
