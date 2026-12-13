#!/bin/sh
# M1: the Cargo workspace builds clean and a person sees "verify: OK"
# (ACCEPTANCE.md M1). Evidence: .git/openloop-evidence/m01.txt.
set -u
. "$(dirname "$0")/lib.sh"
MILE=m01
log=$(evidence_file m01.txt)
( cd "$REPO_DIR" && ./verify.sh ) >"$log" 2>&1
rc=$?
[ "$rc" -eq 0 ] || fail "verify.sh exited $rc (see $log)"
grep -qx 'verify: OK' "$log" || fail "verify.sh printed no 'verify: OK' line (see $log)"
pass
