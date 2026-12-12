#!/bin/sh
# M5: CPUTEST.COM prints a run of passed-test letters then "CPU TESTS OK"
# and exits 0 (ACCEPTANCE.md M5). Fixture: CPUTEST.COM from REFERENCES.md.
# Evidence: .git/openloop-evidence/m05.txt.
set -u
. "$(dirname "$0")/lib.sh"
MILE=m05
com=$(fetch_fixture CPUTEST.COM https://altairclone.com/downloads/cpu_tests/CPUTEST.COM) \
	|| fail "could not fetch CPUTEST.COM from REFERENCES.md URL"
log=$(evidence_file m05.txt)
run_cli cpm "$com" >"$log" 2>&1
rc=$?
pl=$(grep -n 'CPU TESTS OK' "$log" | head -1 | cut -d: -f1)
[ -n "$pl" ] || fail "output lacks 'CPU TESTS OK' (exit $rc; see $log)"
[ "$rc" -eq 0 ] || fail "exit $rc, want 0 (see $log)"
# the letters before the pass line are passed tests (GOAL.md success #3)
before=$(head -n $((pl - 1)) "$log" | tr -cd 'A-Z' | wc -c)
[ "$before" -ge 4 ] || fail "only $before passed-test letters before 'CPU TESTS OK', want a run (see $log)"
pass
