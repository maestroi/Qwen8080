#!/bin/sh
# M5: real programs run from the prompt (ACCEPTANCE.md M5 / GOAL outcome 4):
# after `i8080 disk put cpm.img TST8080.COM 8080EXM.COM`, typing TST8080 at
# A> prints "CPU IS OPERATIONAL" and returns to A>, and 8080EXM prints "PASS!"
# per group and ends "Tests complete". Red until M5 closes.
# Evidence: .git/openloop-evidence/cpm05.txt.
set -u
. "$(dirname "$0")/lib.sh"
MILE=cpm05
log=$(evidence_file cpm05.txt)
: >"$log"

bin=$(ensure_release) || fail "release build failed"
tst=$(fetch_fixture TST8080.COM https://altairclone.com/downloads/cpu_tests/TST8080.COM) \
	|| fail "fetch TST8080.COM"
exm=$(fetch_fixture 8080EXM.COM https://altairclone.com/downloads/cpu_tests/8080EXM.COM) \
	|| fail "fetch 8080EXM.COM"

img=$REPO_DIR/fixtures/cpm05.img
rm -f "$img"
"$bin" mkdisk "$img" >>"$log" 2>&1 || fail "mkdisk failed"
( cd "$REPO_DIR/fixtures" && "$bin" disk put "$img" "$tst" "$exm" ) >>"$log" 2>&1 \
	|| fail "disk put failed"

# TST8080 from the prompt: verdict, then back to A>.
keys=$REPO_DIR/fixtures/cpm05-keys.txt
printf '100 TST8080\n100 \n' >"$keys"
out=$(timeout 300 "$bin" boot --headless --keys "$keys" --until 'A>' "$img" 2>>"$log")
rc=$?
printf '%s\n' "$out" >>"$log"
[ "$rc" -eq 0 ] || fail "headless TST8080 run exited $rc"
printf '%s\n' "$out" | grep -q 'CPU IS OPERATIONAL' || fail "no 'CPU IS OPERATIONAL'"
[ "$(printf '%s\n' "$out" | grep -c 'A>')" -ge 2 ] || fail "no return to A> after TST8080"

# 8080EXM from the prompt: PASS! per group, ends "Tests complete".
printf '100 8080EXM\n100 \n' >"$keys"
out=$(timeout 900 "$bin" boot --headless --keys "$keys" --until 'Tests complete' "$img" 2>>"$log")
rc=$?
printf '%s\n' "$out" >>"$log"
[ "$rc" -eq 0 ] || fail "headless 8080EXM run exited $rc"
[ "$(printf '%s\n' "$out" | grep -c 'PASS!')" -ge 1 ] || fail "no 'PASS!' group line"
printf '%s\n' "$out" | tail -n 1 | grep -q 'Tests complete' \
	|| fail "output does not end with 'Tests complete'"
pass