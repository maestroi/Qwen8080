#!/bin/sh
# M7: what is written to a disk stays (ACCEPTANCE.md M7 / GOAL outcome 6):
# `ED NOTE.TXT` (I, type a line, Ctrl-Z, E), quit with Ctrl-]; boot again,
# `TYPE NOTE.TXT` shows the line; `i8080 disk get` gives the same text on the
# host; and an emulator killed mid-session loses nothing already written.
# Red until M7 closes. Evidence: .git/openloop-evidence/cpm07.txt.
set -u
. "$(dirname "$0")/lib.sh"
MILE=cpm07
log=$(evidence_file cpm07.txt)
: >"$log"

bin=$(ensure_release) || fail "release build failed"
line='written under ED, survives reboot'
# The reference ED (the shipped DRI ED.COM) stores text uppercased — its own
# listing echoes the typed lowercase line, but TYPE and `disk get` show the
# stored bytes uppercase (NOTES.md 2026-12-13, M7 repair). Expect the exact
# reference rendering, not a case-insensitive match.
shown='WRITTEN UNDER ED, SURVIVES REBOOT'

img=$REPO_DIR/fixtures/cpm07.img
rm -f "$img"
"$bin" mkdisk "$img" >>"$log" 2>&1 || fail "mkdisk failed"

# Write NOTE.TXT with ED, then quit with Ctrl-] (keys per GOAL outcome 7:
# delay ms + text; empty text = Enter; ^Z / ^] are control keys).
keys=$REPO_DIR/fixtures/cpm07-keys.txt
printf "100 ED NOTE.TXT\n100 \n100 I\n100 \n100 $line\n100 \n100 ^Z\n100 \n100 E\n100 \n100 ^]\n" >"$keys"
out=$(timeout 300 "$bin" boot --headless --keys "$keys" "$img" 2>>"$log")
rc=$?
printf '%s\n' "$out" >>"$log"
[ "$rc" -eq 0 ] || fail "ED session exited $rc (Ctrl-] did not quit cleanly)"

# Boot again: TYPE shows the line.
printf '100 TYPE NOTE.TXT\n100 \n' >"$keys"
out=$(timeout 300 "$bin" boot --headless --keys "$keys" --until "$shown" "$img" 2>>"$log")
rc=$?
printf '%s\n' "$out" >>"$log"
[ "$rc" -eq 0 ] || fail "second boot exited $rc"
printf '%s\n' "$out" | grep -q "$shown" || fail "TYPE NOTE.TXT did not show the line after reboot"

# The host side: disk get gives the same text.
got=$REPO_DIR/fixtures/cpm07-note.txt
rm -f "$got"
( cd "$REPO_DIR" && "$bin" disk get "$img" NOTE.TXT -o "$got" ) >>"$log" 2>&1 \
	|| fail "disk get NOTE.TXT failed"
grep -q "$shown" "$got" || fail "disk get NOTE.TXT does not contain the line"

# A killed emulator loses nothing already written: fresh image, ED writes a
# line and saves (E), then the process is SIGKILLed before any quit key;
# booting again must still show the line.
img2=$REPO_DIR/fixtures/cpm07-kill.img
rm -f "$img2"
"$bin" mkdisk "$img2" >>"$log" 2>&1 || fail "mkdisk (kill test) failed"
printf "100 ED KILL.TXT\n100 \n100 I\n100 \n100 killed session line\n100 \n100 ^Z\n100 \n100 E\n100 \n999999 \n" >"$keys"
timeout 600 "$bin" boot --headless --keys "$keys" "$img2" >"$REPO_DIR/fixtures/cpm07-kill.out" 2>&1 &
kid=$!
sleep 15
kill -9 "$kid" 2>/dev/null
wait "$kid" 2>/dev/null
printf '100 TYPE KILL.TXT\n100 \n' >"$keys"
out=$(timeout 300 "$bin" boot --headless --keys "$keys" --until 'KILLED SESSION LINE' "$img2" 2>>"$log")
rc=$?
printf '%s\n' "$out" >>"$log"
[ "$rc" -eq 0 ] || fail "post-kill boot exited $rc"
printf '%s\n' "$out" | grep -q 'KILLED SESSION LINE' \
	|| fail "a line saved before SIGKILL did not survive"
pass