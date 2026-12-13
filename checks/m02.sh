#!/bin/sh
# M2: embedded 8080 machine code runs and prints via BDOS CALL 5; the test
# executes the bytes and asserts exact printed characters (ACCEPTANCE.md M2).
# Evidence: .git/openloop-evidence/m02.txt.
set -u
. "$(dirname "$0")/lib.sh"
MILE=m02
log=$(evidence_file m02.txt)
( cd "$REPO_DIR" && cargo test -p i8080-core --test m2_bdos ) >"$log" 2>&1
rc=$?
[ "$rc" -eq 0 ] || fail "cargo test m2_bdos exited $rc (see $log)"
grep -q 'test result: ok\.' "$log" || fail "no 'test result: ok.' in test output (see $log)"
grep -qE 'test result: ok\. [1-9][0-9]* passed' "$log" || fail "no test actually passed (see $log)"
pass
