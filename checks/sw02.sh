#!/bin/sh
# sw02 — ACCEPTANCE M2 / GOAL outcome 2: BBC BASIC sign-on + program +
# RUN/LIST + BYE. The unmodified 18944-byte BBCBASIC.COM is fetched from
# the REFERENCES.md URL (rtrussell/BBCZ80 bin/cpm/BBCBASIC.COM) — the size
# pins the unmodified-program fact — and the real product command is
# `i8080 basic --headless --keys …` (GOAL outcome 6's keys-file format:
# '<delay-ms> <text>', empty text = Enter). The verdicts are GOAL.md's own
# quotes, never this program's output: the sign-on `BBC BASIC (Z80) Version
# 5.00` and `(C) Copyright R.T.Russell 2025` then `>`; `RUN` of `10 FOR
# I=1 TO 3`/`20 PRINT I*I`/`30 NEXT` prints three lines ending in `1`, `4`
# and `9` (BBC BASIC right-aligns and pads them); `LIST` shows the three
# lines; `BYE` leaves the emulator back at the host shell (GOAL outcome 2 as
# restored in 552d9cb — "`*BYE` ... leaves the emulator back at the shell
# prompt on a clean line, with the terminal as it was": the warm boot ends
# the session, CP/M's `A>` never comes up). The
# exit command is `*BYE`: in the unmodified v5.00 COM, BYE is an OSCLI (`*`)
# command, not a BASIC keyword — BBCZ80 src/CMOS.Z80's COMDS maps 'BY'+'E'
# to the DIST BYE entry (REBOOT = RST 0, the CP/M warm boot GOAL's fact
# describes); bare `BYE` is not in the keyword table and answers "Mistake".
# Red until M2 closes (closed 2026-12-15 — the evidence file carries the
# session). Evidence: .git/openloop-evidence/sw02.txt. Probe hooks:
# optional $1 product binary, Z_FIXTURES (lib.sh).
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
# The keys type the program, RUN, LIST, then `*BYE` + Enter — the unmodified
# COM's exit command (an OSCLI `*` command; see the header).
printf '100 10 FOR I=1 TO 3\n100 \n100 20 PRINT I*I\n100 \n100 30 NEXT\n100 \n100 RUN\n100 \n100 LIST\n100 \n100 *BYE\n100 \n' >"$k"

out=$(timeout 300 "$bin" basic --headless --keys "$k" 2>&1)
rc=$?
printf 'basic --headless --keys (FOR/PRINT/NEXT, RUN, LIST, *BYE) -> rc %s:\n%s\n' "$rc" "$out" >>"$log"
[ "$rc" -eq 0 ] || fail "basic exited $rc, want 0 (GOAL outcome 2)"
# BBC BASIC's console is CRLF-terminated; judge the lines, not the bytes.
cr=$(printf '%s\n' "$out" | tr -d '\r')
printf '%s\n' "$cr" | grep -q 'BBC BASIC (Z80) Version 5.00' \
	|| fail "no sign-on 'BBC BASIC (Z80) Version 5.00' (GOAL outcome 2)"
printf '%s\n' "$cr" | grep -q 'Copyright R.T.Russell 2025' \
	|| fail "no '(C) Copyright R.T.Russell 2025' line (GOAL outcome 2)"
printf '%s\n' "$cr" | grep -q '>' || fail "no '>' prompt (GOAL outcome 2)"
# RUN prints three lines ending in 1, 4 and 9 — GOAL's own wording (BBC
# BASIC right-aligns and pads them; an exact-line grep is stricter than GOAL).
for v in 1 4 9; do
	printf '%s\n' "$cr" | grep -q "$v\$" \
		|| fail "RUN output has no line ending in '$v' (GOAL outcome 2: 1, 4, 9)"
done
# LIST shows the three lines — in the output between the `>LIST` echo and
# the `*BYE` echo (the typed lines echo too), modulo BASIC's re-indentation
# (its LIST writes `   20   PRINT I*I`).
listed=$(printf '%s\n' "$cr" | awk '/^>LIST$/{f=1;next} f&&/\*BYE/{f=0} f')
[ -n "$listed" ] || fail "no output after the '>LIST' echo (GOAL outcome 2)"
for ln in '10 +FOR +I=1 +TO +3' '20 +PRINT +I\*I' '30 +NEXT'; do
	printf '%s\n' "$listed" | grep -qE "$ln" \
		|| fail "LIST does not show '$ln' (GOAL outcome 2)"
done
# T4 / GOAL outcome 2 as restored (552d9cb): `*BYE` leaves the emulator back
# at the host shell — the warm boot ends the session (BootBus::wboot_exit),
# so CP/M's prompt never appears and the run's last word is the `*BYE` echo
# on a clean line, exit 0.
printf '%s\n' "$cr" | grep -q 'A>' \
	&& fail "the run reached CP/M's 'A>' prompt — *BYE must leave the emulator back at the host shell (GOAL outcome 2 restored)"
last=$(printf '%s\n' "$cr" | grep -v '^[[:space:]]*$' | tail -n 1)
case "$last" in
*BYE) ;;
*) fail "the run does not end on the '*BYE' echo on a clean line (GOAL outcome 2): last line '$last'" ;;
esac
pass