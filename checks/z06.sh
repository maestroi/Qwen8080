#!/bin/sh
# z06 — ACCEPTANCE M6 (GOAL outcome 5): the 8080 stays an 8080. Negative
# check: `i8080 cpm ZEXDOC.COM` with NO `--cpu z80` must NOT end with all
# 67 `OK` lines and `Tests complete` (ZEXDOC is Z80-only; under the 8080 it
# garbles and never completes — DIRECTION baseline 2026-12-14). A timeout is
# not a failure here: the partial output is judged by the same rule.
# Fixtures: Z_FIXTURES (probe hook: a fake ZEXDOC.COM that prints the pass
# screen must flip this to FAIL). Optional $1: product binary override.
# Evidence: .git/openloop-evidence/z06.txt.
set -u
. "$(dirname "$0")/lib.sh"
MILE=z06
log=$(evidence_file z06.txt)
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

out=$(timeout 600 "$bin" cpm "$zex" 2>&1)
rc=$?
printf 'cpm ZEXDOC.COM (default 8080) -> rc %s:\n' "$rc" >>"$log"
printf '%s\n' "$out" | tail -n 20 >>"$log"

oks=$(printf '%s\n' "$out" | grep -c '  OK')
if printf '%s\n' "$out" | grep -q 'Tests complete' \
	&& [ "$oks" -ge 67 ]; then
	fail "the 8080 ran ZEXDOC to completion ($oks OK + Tests complete) — it stopped being an 8080"
fi
pass
