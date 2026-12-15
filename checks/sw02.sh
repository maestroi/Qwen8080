#!/bin/sh
# sw02 — ACCEPTANCE M2 / GOAL outcome 2: BBC BASIC sign-on + program +
# RUN/LIST + BYE. The unmodified 18944-byte BBCBASIC.COM is fetched from
# the REFERENCES.md URL (rtrussell/BBCZ80 bin/cpm/BBCBASIC.COM) — the size
# pins the unmodified-program fact — and the real product command is
# `i8080 basic --headless --keys …` (GOAL outcome 6's keys-file format:
# '<delay-ms> <text>', empty text = Enter). The verdicts are GOAL.md's own
# quotes, never this program's output: the sign-on `BBC BASIC (Z80) Version
# 5.00` and `(C) Copyright R.T.Russell 2025` then `>`; `10 FOR I=1 TO 3`,
# `20 PRINT I*I`, `30 NEXT`, `RUN` prints the lines 1, 4 and 9; `LIST`
# shows the three lines; `BYE` exits 0 on a clean line. Red until M2
# closes — the `basic` subcommand does not exist yet (the CLI prints usage,
# exit 1); that redness is the measurement, not a claim. Evidence:
# .git/openloop-evidence/sw02.txt. Probe hooks: optional $1 product binary,
# Z_FIXTURES (lib.sh).
set -u
. "$(dirname "$0")/lib.sh"
MILE=sw02
log=$(evidence_file sw02.txt)
: >"$log"

if [ $# -ge 1 ]; then
	[ -x "$1" ] || fail "binary $1 not found/executable"
	bin=$1
	printf 'bin (override): %s\n' "$bin" >>"$log"
else
	bin=$(ensure_release) || fail "release build failed"
fi

# Fixture sanity: the reference program, unmodified, at its documented size.
bbc=$(fetch_fixture BBCBASIC.COM https://raw.githubusercontent.com/rtrussell/BBCZ80/master/bin/cpm/BBCBASIC.COM) \
	|| fail "fetch BBCBASIC.COM from rtrussell/BBCZ80"
size=$(stat -c %s "$bbc")
printf 'BBCBASIC.COM: %s bytes (REFERENCES.md: 18944)\n' "$size" >>"$log"
[ "$size" -eq 18944 ] || fail "BBCBASIC.COM is $size bytes, REFERENCES.md says 18944"

d=$(mktemp -d /tmp/opencode/sw02-XXXX)
k=$d/keys
printf '100 10 FOR I=1 TO 3\n100 \n100 20 PRINT I*I\n100 \n100 30 NEXT\n100 \n100 RUN\n100 \n100 LIST\n100 \n100 BYE\n100 \n' >"$k"

out=$(timeout 300 "$bin" basic --headless --keys "$k" 2>&1)
rc=$?
printf 'basic --headless --keys (FOR/PRINT/NEXT, RUN, LIST, BYE) -> rc %s:\n%s\n' "$rc" "$out" >>"$log"
[ "$rc" -eq 0 ] || fail "basic exited $rc, want 0 — no sign-on (the subcommand does not exist yet)"
printf '%s\n' "$out" | grep -q 'BBC BASIC (Z80) Version 5.00' \
	|| fail "no sign-on 'BBC BASIC (Z80) Version 5.00' (GOAL outcome 2)"
printf '%s\n' "$out" | grep -q 'Copyright R.T.Russell 2025' \
	|| fail "no '(C) Copyright R.T.Russell 2025' line (GOAL outcome 2)"
printf '%s\n' "$out" | grep -q '>' || fail "no '>' prompt (GOAL outcome 2)"
# RUN of the FOR/PRINT/NEXT program prints its three results, 1, 4 and 9.
for v in 1 4 9; do
	printf '%s\n' "$out" | grep -qx "$v" \
		|| fail "RUN output has no line '$v' (GOAL outcome 2: 1, 4, 9)"
done
# LIST shows the three program lines.
for ln in '10 FOR I=1 TO 3' '20 PRINT I*I' '30 NEXT'; do
	printf '%s\n' "$out" | grep -q "$ln" \
		|| fail "LIST does not show '$ln' (GOAL outcome 2)"
done
pass