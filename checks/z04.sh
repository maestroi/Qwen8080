#!/bin/sh
# z04 — ACCEPTANCE M4/M10 (GOAL outcome 3): ZEXALL on the Z80 core.
# GOAL.md's verdict: `i8080 cpm --cpu z80 ZEXALL.COM` gives the same screen
# as ZEXDOC — banner `Z80 instruction exerciser`, all 67 lines `  OK`,
# `Tests complete` (ZEXALL masks flag bits FFh, checking all eight).
# Fixture: anotherlin/z80emu testfiles zexall.com (REFERENCES.md).
# Red until M3–M7 land the Z80 execution.
# Optional $1: product binary override (probe hook). Fixtures: Z_FIXTURES.
# Evidence: .git/openloop-evidence/z04.txt.
set -u
. "$(dirname "$0")/lib.sh"
MILE=z04
log=$(evidence_file z04.txt)
: >"$log"

if [ $# -ge 1 ]; then
	[ -x "$1" ] || fail "binary $1 not found/executable"
	bin=$1
	printf 'bin (override): %s\n' "$bin" >>"$log"
else
	bin=$(ensure_release) || fail "release build failed"
fi

zex=$(fetch_fixture ZEXALL.COM https://raw.githubusercontent.com/anotherlin/z80emu/master/testfiles/zexall.com) \
	|| fail "fetch ZEXALL.COM"

out=$(timeout 900 "$bin" cpm --cpu z80 "$zex" 2>&1)
rc=$?
printf 'cpm --cpu z80 ZEXALL.COM -> rc %s:\n' "$rc" >>"$log"
printf '%s\n' "$out" | tail -n 20 >>"$log"
[ "$rc" -eq 124 ] && fail "ZEXALL did not finish within 900s"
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
