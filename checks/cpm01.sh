#!/bin/sh
# M1: old behaviour intact — the gate is green and the reference CPU test
# still passes (ACCEPTANCE.md M1: ./verify.sh passes fmt/build/test/clippy;
# `i8080 cpm fixtures/TST8080.COM` ends with "CPU IS OPERATIONAL").
# Evidence: .git/openloop-evidence/cpm01.txt.
set -u
. "$(dirname "$0")/lib.sh"
MILE=cpm01
log=$(evidence_file cpm01.txt)
: >"$log"

bin=$(ensure_release) || fail "release build failed"

( cd "$REPO_DIR" && ./verify.sh ) >>"$log" 2>&1
rc=$?
[ "$rc" -eq 0 ] || fail "verify.sh exited $rc (see $log)"
grep -qx 'verify: OK' "$log" || fail "verify.sh printed no 'verify: OK' line (see $log)"

tst=$(fetch_fixture TST8080.COM https://altairclone.com/downloads/cpu_tests/TST8080.COM) \
	|| fail "fetch TST8080.COM from altairclone failed"

out=$("$bin" cpm "$tst" 2>>"$log")
rc=$?
printf '%s\n' "$out" >>"$log"
[ "$rc" -eq 0 ] || fail "cpm TST8080.COM exited $rc"
printf '%s\n' "$out" | grep -qi panic && fail "output mentions panic"
printf '%s\n' "$out" | tail -n 1 | grep -q 'CPU IS OPERATIONAL' \
	|| fail "output does not end with 'CPU IS OPERATIONAL' (see $log)"
pass