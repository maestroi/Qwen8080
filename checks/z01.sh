#!/bin/sh
# z01 — ACCEPTANCE M1 (GOAL outcome 0 + PLAN M1): the `--cpu` flag is live
# end to end. GOAL.md's verdicts: `i8080 --help` names `--cpu` with its two
# values `8080` and `z80`; an unknown value (`cpm --cpu ppc ...`) gives a
# one-line error naming both values and exit code 1; and the selection path
# runs a real program — TST8080 under `--cpu z80` prints its reference
# verdict `CPU IS OPERATIONAL` on the last line (fixtures/TST8080.COM,
# altairclone; not a self-golden).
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

# 3. the flag reaches the core: TST8080's own documented verdict under z80.
tst=$(fetch_fixture TST8080.COM https://altairclone.com/downloads/cpu_tests/TST8080.COM) \
	|| fail "fetch TST8080.COM"
out=$(timeout 300 "$bin" cpm --cpu z80 "$tst" 2>&1)
rc=$?
printf 'cpm --cpu z80 TST8080.COM -> rc %s:\n%s\n' "$rc" "$out" >>"$log"
last=$(printf '%s\n' "$out" | tail -n 1)
printf '%s\n' "$last" | grep -q 'CPU IS OPERATIONAL' \
	|| fail "TST8080 under --cpu z80 last line is '$last', want 'CPU IS OPERATIONAL'"
pass
