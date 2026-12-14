#!/bin/sh
# z02 — ACCEPTANCE M2 (GOAL outcome 1): the default 8080 is untouched.
# GOAL.md's verdicts: under `i8080 cpm` with no flag, TST8080 still prints
# `CPU IS OPERATIONAL` and 8080EXM passes every group ending `Tests
# complete` (the repo's established 8080EXM verdict: >=1 `PASS!` group
# line, 0 ERROR lines, last line `Tests complete` — checks/m06.sh), and the
# assembler still reproduces the reference TST8080.COM byte for byte (the
# zero-padded asm output vs the fetched .COM; games/verify.sh guard the
# rest of "every existing check still pass"). Red until M2 closes.
# Optional $1: product binary override (probe hook). Fixtures: Z_FIXTURES.
# Evidence: .git/openloop-evidence/z02.txt.
set -u
. "$(dirname "$0")/lib.sh"
MILE=z02
log=$(evidence_file z02.txt)
: >"$log"

if [ $# -ge 1 ]; then
	[ -x "$1" ] || fail "binary $1 not found/executable"
	bin=$1
	printf 'bin (override): %s\n' "$bin" >>"$log"
else
	bin=$(ensure_release) || fail "release build failed"
fi

tst=$(fetch_fixture TST8080.COM https://altairclone.com/downloads/cpu_tests/TST8080.COM) \
	|| fail "fetch TST8080.COM"
exm=$(fetch_fixture 8080EXM.COM https://altairclone.com/downloads/cpu_tests/8080EXM.COM) \
	|| fail "fetch 8080EXM.COM"

# 1. TST8080 on the default CPU: the reference verdict.
out=$(timeout 300 "$bin" cpm "$tst" 2>&1)
rc=$?
printf 'cpm TST8080.COM -> rc %s:\n%s\n' "$rc" "$out" >>"$log"
printf '%s\n' "$out" | grep -q 'CPU IS OPERATIONAL' \
	|| fail "default 8080: no 'CPU IS OPERATIONAL'"

# 2. 8080EXM on the default CPU: every group passes, ends "Tests complete".
out=$(timeout 1800 "$bin" cpm "$exm" 2>&1)
rc=$?
printf 'cpm 8080EXM.COM -> rc %s (tail):\n' "$rc" >>"$log"
printf '%s\n' "$out" | tail -n 5 >>"$log"
[ "$rc" -eq 124 ] && fail "8080EXM did not finish within 1800s"
printf '%s\n' "$out" | grep -q 'PASS!' || fail "8080EXM: no 'PASS!' group line"
if printf '%s\n' "$out" | grep -q 'ERROR'; then
	fail "8080EXM: an ERROR line appears"
fi
printf '%s\n' "$out" | tail -n 1 | grep -q 'Tests complete' \
	|| fail "8080EXM does not end with 'Tests complete'"

# 3. the 8080 assembler still reproduces the reference .COM (zero-padded to
# whole 128-byte records, per GOAL.md and checks/m07.sh).
asmout=$FIXTURES/z02-tst8080.bin
"$bin" asm "$REPO_DIR/fixtures/TST8080.ASM" -o "$asmout" >>"$log" 2>&1 \
	|| fail "asm TST8080.ASM failed"
mkdir -p /tmp/opencode
len=$(stat -c %s "$asmout" 2>/dev/null || echo 0)
pad=$(( (128 - len % 128) % 128 ))
cp "$asmout" /tmp/opencode/z02-b.bin
[ "$pad" -eq 0 ] || dd if=/dev/zero bs=1 count="$pad" >>/tmp/opencode/z02-b.bin 2>/dev/null
clen=$(stat -c %s "$tst" 2>/dev/null || echo 0)
printf 'asm %s bytes -> %s padded vs TST8080.COM %s bytes\n' "$len" "$((len + pad))" "$clen" >>"$log"
cmp -s "$tst" /tmp/opencode/z02-b.bin \
	|| fail "zero-padded assembler output differs from TST8080.COM"
pass
