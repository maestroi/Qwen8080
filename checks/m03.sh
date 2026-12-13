#!/bin/sh
# M3: `i8080 cpm TST8080.COM` prints "CPU IS OPERATIONAL" and exits 0; a
# missing file gives a one-line error and exit 1, never a panic (GOAL.md,
# ACCEPTANCE.md M3). Fixture: TST8080.COM from REFERENCES.md.
# Evidence: .git/openloop-evidence/m03.txt.
set -u
. "$(dirname "$0")/lib.sh"
MILE=m03
com=$(fetch_fixture TST8080.COM https://altairclone.com/downloads/cpu_tests/TST8080.COM) \
	|| fail "could not fetch TST8080.COM from REFERENCES.md URL"
log=$(evidence_file m03.txt)
run_cli cpm "$com" >"$log" 2>&1
rc=$?
grep -q 'CPU IS OPERATIONAL' "$log" || fail "output lacks 'CPU IS OPERATIONAL' (exit $rc; see $log)"
[ "$rc" -eq 0 ] || fail "exit $rc, want 0 (see $log)"
# error path: missing file -> exactly one line, exit 1, no panic
err=$(mktemp)
run_cli cpm "$FIXTURES/no-such-file.COM" >"$err" 2>&1
rc2=$?
nlines=$(awk 'NF' "$err" | wc -l)
{ echo "--- missing-file error path (exit $rc2) ---"; cat "$err"; } >>"$log"
rm -f "$err"
grep -qi 'panic' "$log" && fail "panicked on a missing file (see $log)"
[ "$rc2" -eq 1 ] || fail "missing file: exit $rc2, want 1 (see $log)"
[ "$nlines" -eq 1 ] || fail "missing file: $nlines lines of output, want one line (see $log)"
pass
