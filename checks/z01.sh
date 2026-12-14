#!/bin/sh
# z01 — ACCEPTANCE M1 (GOAL outcome 0 + PLAN M1) + the 2026-12-14 fix: the
# `--cpu` flag is live end to end, compared to what GOAL.md actually
# requires: `--help` names `--cpu` with both values `8080` and `z80`; an
# unknown value (`cpm --cpu ppc ...`) gives a one-line error naming both
# values and exit code 1; the DEFAULT 8080 run of TST8080 (fixtures,
# altairclone) ends with the reference verdict `CPU IS OPERATIONAL`
# (GOAL outcome 1 — the ROM's own OKCPU string, TST8080.ASM line 81); and
# `--cpu z80` reaches the core and runs TST8080 to ITS OWN verdict: the
# ROM's failure-handler text `CPU HAS FAILED` (its NGCPU string, line 83)
# as the last line, with no `CPU IS OPERATIONAL` anywhere — a real Z80's
# P/V is overflow-after-arithmetic (GOAL.md L20), so TST8080's
# parity-after-arithmetic branch takes its failure handler; the operational
# verdict appearing instead would mean the flag never left the 8080 path
# (a stub). Both verdict strings are the ROM's own listing text, not a
# golden of this program's output.
# Optional $1: product binary to check instead of a fresh release build —
# probe hook so the check can be seen to fail on a deliberately wrong one.
# Evidence: .git/openloop-evidence/z01.txt.
set -u
. "$(dirname "$0")/lib.sh"
MILE=z01
log=$(evidence_file z01.txt)
: >"$log"

if [ $# -ge 1 ]; then
	[ -x "$1" ] || fail "binary $1 not found/executable"
	bin=$1
	printf 'bin (override): %s\n' "$bin" >>"$log"
else
	bin=$(ensure_release) || fail "release build failed"
fi

# 1. help names the flag and both values.
help=$("$bin" --help 2>&1)
printf '%s\n' "$help" >>"$log"
printf '%s\n' "$help" | grep -q -- '--cpu' \
	|| fail "--help does not name --cpu"
printf '%s\n' "$help" | grep -Eq '8080.*z80' \
	|| fail "--help does not name both values 8080 and z80"

# 2. unknown value: one line, names both values, exit 1 (before file checks).
errf=/tmp/opencode/z01err.txt
mkdir -p /tmp/opencode
"$bin" cpm --cpu ppc README.md >"$errf" 2>&1
rc=$?
printf 'cpm --cpu ppc README.md -> rc %s:\n' "$rc" >>"$log"
cat "$errf" >>"$log"
[ "$rc" -eq 1 ] || fail "unknown --cpu value exited $rc, want 1"
lines=$(wc -l <"$errf")
[ "$lines" -eq 1 ] || fail "error is $lines lines, want exactly 1"
grep -Eq '8080.*z80' "$errf" || fail "error does not name both values"

# 3. GOAL outcome 1: the default 8080 still ends with the reference verdict.
tst=$(fetch_fixture TST8080.COM https://altairclone.com/downloads/cpu_tests/TST8080.COM) \
	|| fail "fetch TST8080.COM"
out=$(timeout 300 "$bin" cpm "$tst" 2>&1)
rc=$?
printf 'cpm TST8080.COM (default 8080) -> rc %s:\n%s\n' "$rc" "$out" >>"$log"
last=$(printf '%s\n' "$out" | tail -n 1)
printf '%s\n' "$last" | grep -q 'CPU IS OPERATIONAL' \
	|| fail "default 8080: TST8080 last line is '$last', want 'CPU IS OPERATIONAL' (GOAL outcome 1)"

# 4. --cpu z80 reaches the core: TST8080 runs to its own (failure) verdict,
# not the 8080 one — the flag provably changed the CPU the ROM ran on.
out=$(timeout 300 "$bin" cpm --cpu z80 "$tst" 2>&1)
rc=$?
printf 'cpm --cpu z80 TST8080.COM -> rc %s:\n%s\n' "$rc" "$out" >>"$log"
[ "$rc" -eq 0 ] || fail "cpm --cpu z80 TST8080.COM exited $rc, want 0"
last=$(printf '%s\n' "$out" | tail -n 1)
printf '%s\n' "$last" | grep -q 'CPU HAS FAILED' \
	|| fail "TST8080 under --cpu z80 never reached its own verdict — last line is '$last', want the ROM's failure text 'CPU HAS FAILED'"
printf '%s\n' "$out" | grep -q 'CPU IS OPERATIONAL' \
	&& fail "TST8080 under --cpu z80 printed the 8080 verdict '$last' — the --cpu flag did not reach the Z80 core (stub; a real Z80 fails TST8080's parity-after-arithmetic branch, GOAL.md L20)"
pass
