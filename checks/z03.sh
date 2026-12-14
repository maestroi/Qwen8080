#!/bin/sh
# z03 — ACCEPTANCE M3/M8 (GOAL outcome 2): ZEXDOC on the Z80 core.
# GOAL.md's verdict: `i8080 cpm --cpu z80 ZEXDOC.COM` prints the banner
# `Z80 instruction exerciser`, then all 67 test lines ending `  OK`, then
# `Tests complete`; no line shows `ERROR **** crc expected:`. Fixture:
# anotherlin/z80emu testfiles zexdoc.com (REFERENCES.md), 8704 bytes.
# Red until M3–M7 land the Z80 execution.
# Optional $1: product binary override (probe hook). Fixtures: Z_FIXTURES.
# Evidence: .git/openloop-evidence/z03.txt.
set -u
. "$(dirname "$0")/lib.sh"
MILE=z03
log=$(evidence_file z03.txt)
: >"$log"

if [ $# -ge 1 ]; then
	[ -x "$1" ] || fail "binary $1 not found/executable"
	bin=$1
	printf 'bin (override): %s\n' "$bin" >>"$log"
else
	bin=$(ensure_release) || fail "release build failed"
fi

zex=$(fetch_fixture ZEXDOC.COM https://raw.githubusercontent.com/anotherlin/z80emu/master/testfiles/zexdoc.com) \
	|| fail "fetch ZEXDOC.COM"

out=$(timeout 900 "$bin" cpm --cpu z80 "$zex" 2>&1)
rc=$?
printf 'cpm --cpu z80 ZEXDOC.COM -> rc %s:\n' "$rc" >>"$log"
printf '%s\n' "$out" | tail -n 20 >>"$log"
[ "$rc" -eq 124 ] && fail "ZEXDOC did not finish within 900s"
printf '%s\n' "$out" | grep -q 'Z80 instruction exerciser' \
	|| fail "no banner 'Z80 instruction exerciser'"
oks=$(printf '%s\n' "$out" | grep -c '  OK')
[ "$oks" -eq 67 ] || fail "$oks '  OK' lines, want 67"
printf '%s\n' "$out" | grep -q 'Tests complete' \
	|| fail "no 'Tests complete'"
if printf '%s\n' "$out" | grep -q 'ERROR \*\*\*\*'; then
	fail "a group shows 'ERROR **** crc expected:'"
fi
pass
