#!/bin/sh
# M10 (headless proxy): the game plays — a pty drive sends paced canned keys
# (C coin, 1 start, arrows, Space fire, Esc out) to `i8080 play
# games/invaders.bin`; the capture must show the status line, the screen
# redrawing frame to frame, and no crash. The real check is the [ux] play.
# Evidence: .git/openloop-evidence/m10.txt.
set -u
. "$(dirname "$0")/lib.sh"
MILE=m10
log=$(evidence_file m10.txt)
( cd "$REPO_DIR" && cargo build --release ) >"$log" 2>&1 || fail "cargo build --release failed (see $log)"
[ -s "$REPO_DIR/games/invaders.bin" ] || fail "games/invaders.bin not built (M9 not done)"
python3 "$REPO_DIR/checks/pty_drive.py" "$log" 90 -- \
	./target/release/i8080 play games/invaders.bin <<'ACTIONS'
sleep 1.0
send C
sleep 0.5
send 1
sleep 2.0
send \x1b[D
sleep 0.4
send \x1b[C
sleep 0.4
send \x20
sleep 0.3
send \x20
sleep 4.0
send \x1b
sleep 0.7
send \x1b
sleep 0.5
ACTIONS
rc=$?
[ "$rc" -eq 0 ] || fail "pty session ended rc=$rc (1=product exit!=0, 2=timeout, 3=crash on signal); see $log"
grep -q 'C coin' "$log" || fail "capture lacks status line 'C coin' (see $log)"
grep -q '1 start' "$log" || fail "capture lacks status line '1 start' (see $log)"
grep -q 'Space fire' "$log" || fail "capture lacks status line 'Space fire' (see $log)"
grep -qi 'panic' "$log" && fail "capture contains 'panic' (see $log)"
escn=$(python3 -c 'import sys;print(open(sys.argv[1],"rb").read().count(b"\x1b["))' "$log")
[ "$escn" -ge 20 ] || fail "only $escn cursor-move escapes in capture — screen not redrawing frame to frame? (see $log)"
pass
