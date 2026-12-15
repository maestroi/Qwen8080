#!/bin/sh
# sw03 — ACCEPTANCE M3 / GOAL outcome 3: SAVE/LOAD persistence + the
# no-image warning. `i8080 basic work.img` (an `i8080 mkdisk` image) starts
# BBC BASIC on that disk with no warning line; the FOR/PRINT/NEXT program
# typed in, `SAVE "SQUARES"`, `BYE` writes it to the image and exits 0;
# `i8080 disk ls work.img` lists `SQUARES.BBC` (the .BBC auto-extension,
# per the BBC manual — bbcbasic.co.uk keyword reference); starting again,
# `LOAD "SQUARES"`, `RUN` prints the same three lines 1/4/9; and bare
# `i8080 basic` (no image) shows the one line before the sign-on saying
# saved programs are lost on exit (GOAL outcome 3). Verdicts are GOAL.md's
# own quotes, never this program's output. Red until M3 closes — `basic`
# does not exist yet; that redness is the measurement. Evidence:
# .git/openloop-evidence/sw03.txt. Probe hooks: optional $1 product binary,
# Z_FIXTURES (lib.sh).
set -u
. "$(dirname "$0")/lib.sh"
MILE=sw03
log=$(evidence_file sw03.txt)
: >"$log"

if [ $# -ge 1 ]; then
	[ -x "$1" ] || fail "binary $1 not found/executable"
	bin=$1
	printf 'bin (override): %s\n' "$bin" >>"$log"
else
	bin=$(ensure_release) || fail "release build failed"
fi

bbc=$(fetch_fixture BBCBASIC.COM https://raw.githubusercontent.com/rtrussell/BBCZ80/master/bin/cpm/BBCBASIC.COM) \
	|| fail "fetch BBCBASIC.COM from rtrussell/BBCZ80"
size=$(stat -c %s "$bbc")
[ "$size" -eq 18944 ] || fail "BBCBASIC.COM is $size bytes, REFERENCES.md says 18944"

d=$(mktemp -d /tmp/opencode/sw03-XXXX)
img=$d/work.img
"$bin" mkdisk --force "$img" >>"$log" 2>&1 || fail "mkdisk $img failed"

# 1. SAVE session: program + SAVE "SQUARES" + BYE, no warning (an image is
# present), exit 0; the program must land as SQUARES.BBC.
k1=$d/save.keys
printf '100 10 FOR I=1 TO 3\n100 \n100 20 PRINT I*I\n100 \n100 30 NEXT\n100 \n100 RUN\n100 \n100 SAVE "SQUARES"\n100 \n100 BYE\n100 \n' >"$k1"
out=$(timeout 300 "$bin" basic --headless --keys "$k1" "$img" 2>&1)
rc=$?
printf 'basic work.img (SAVE "SQUARES", BYE) -> rc %s:\n%s\n' "$rc" "$out" >>"$log"
[ "$rc" -eq 0 ] || fail "basic with an image exited $rc, want 0"
printf '%s\n' "$out" | grep -q 'BBC BASIC (Z80) Version 5.00' \
	|| fail "no sign-on with an image (GOAL outcome 3)"
lsout=$("$bin" disk ls "$img" 2>&1)
printf 'disk ls work.img -> %s\n' "$lsout" >>"$log"
printf '%s\n' "$lsout" | grep -qx 'SQUARES.BBC' \
	|| fail "disk ls does not list SQUARES.BBC (the .BBC auto-extension, GOAL outcome 3)"

# 2. LOAD session: start again, LOAD "SQUARES", RUN prints 1/4/9 again.
k2=$d/load.keys
printf '100 LOAD "SQUARES"\n100 \n100 RUN\n100 \n100 BYE\n100 \n' >"$k2"
out=$(timeout 300 "$bin" basic --headless --keys "$k2" "$img" 2>&1)
rc=$?
printf 'basic work.img (LOAD "SQUARES", RUN, BYE) -> rc %s:\n%s\n' "$rc" "$out" >>"$log"
[ "$rc" -eq 0 ] || fail "second basic exited $rc, want 0"
# BBC BASIC's console is CRLF-terminated and right-aligns its integers
# ("         1"); judge the lines as GOAL words them — three lines ending
# in 1, 4 and 9 (the standing over-strict-grep ruling, as sw02).
cr=$(printf '%s\n' "$out" | tr -d '\r')
for v in 1 4 9; do
	printf '%s\n' "$cr" | grep -q "$v\$" \
		|| fail "loaded program's RUN has no line ending in '$v' (GOAL outcome 3: 1, 4, 9)"
done

# 3. No-image warning: bare basic shows ONE line before the sign-on saying
# saved programs are lost on exit (GOAL outcome 3/6).
k3=$d/bare.keys
printf '100 BYE\n100 \n' >"$k3"
out=$(timeout 300 "$bin" basic --headless --keys "$k3" 2>&1)
rc=$?
printf 'basic (no image) -> rc %s:\n%s\n' "$rc" "$out" >>"$log"
[ "$rc" -eq 0 ] || fail "bare basic exited $rc, want 0"
signon=$(printf '%s\n' "$out" | grep -n 'BBC BASIC (Z80) Version 5.00' | head -n 1 | cut -d: -f1)
[ -n "$signon" ] || fail "bare basic shows no sign-on"
prev=$(printf '%s\n' "$out" | sed -n "$((signon - 1))p")
printf '%s\n' "$prev" | grep -qi 'lost' \
	|| fail "the line before the sign-on ('$prev') does not say saved programs are lost on exit (GOAL outcome 3)"
pass