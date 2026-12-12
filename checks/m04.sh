#!/bin/sh
# M4: 8080PRE.COM prints "8080 Preliminary tests complete" and exits 0
# (ACCEPTANCE.md M4). Fixture: 8080PRE.COM from REFERENCES.md.
# Evidence: .git/openloop-evidence/m04.txt.
set -u
. "$(dirname "$0")/lib.sh"
MILE=m04
com=$(fetch_fixture 8080PRE.COM https://altairclone.com/downloads/cpu_tests/8080PRE.COM) \
	|| fail "could not fetch 8080PRE.COM from REFERENCES.md URL"
log=$(evidence_file m04.txt)
run_cli cpm "$com" >"$log" 2>&1
rc=$?
grep -q '8080 Preliminary tests complete' "$log" \
	|| fail "output lacks '8080 Preliminary tests complete' (exit $rc; see $log)"
[ "$rc" -eq 0 ] || fail "exit $rc, want 0 (see $log)"
pass
