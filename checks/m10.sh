#!/bin/sh
# M10 (headless proxy): the game plays — a pty drive sends paced canned keys
# to `i8080 play games/invaders.bin`; the capture must show the status line,
# the screen redrawing frame to frame, and no crash. The real check is the
# [ux] play.
#
# Also carries the M10 score-observability check (was checks/m10_score.sh,
# QA re-open): a first pty session fires a shot burst while the fleet marches
# and requires the capture's score HUD (game rows 0-6, cols 0-17) to show a
# correct 0000 at play start AND to change during play — expected pixels
# computed from the committed invaders.asm FONT table and documented layout
# (reference material, not this program's output). Both sessions keep their
# original tuned action lists and assertions.
# Evidence: .git/openloop-evidence/m10.txt (play capture) and
# .git/openloop-evidence/m10_score.txt (score capture).
set -u
. "$(dirname "$0")/lib.sh"
MILE=m10
log=$(evidence_file m10.txt)
slog=$(evidence_file m10_score.txt)
( cd "$REPO_DIR" && cargo build --release ) >"$log" 2>&1 || fail "cargo build --release failed (see $log)"
[ -s "$REPO_DIR/games/invaders.bin" ] || fail "games/invaders.bin not built (M9 not done)"

# --- session 1: score observability (10-shot burst, HUD 0000 then changes) ---
python3 "$REPO_DIR/checks/pty_drive.py" "$slog" 60 -- \
	./target/release/i8080 play games/invaders.bin <<'ACTIONS'
sleep 1.0
send C
sleep 0.5
send 1
sleep 0.8
send \x20
sleep 0.45
send \x20
sleep 0.45
send \x20
sleep 0.45
send \x20
sleep 0.45
send \x20
sleep 0.45
send \x20
sleep 0.45
send \x20
sleep 0.45
send \x1b[D
sleep 0.3
send \x20
sleep 0.45
send \x1b[C
sleep 0.3
send \x20
sleep 1.5
send \x1b
sleep 0.7
send \x1b
sleep 0.5
ACTIONS
rc=$?
[ "$rc" -eq 0 ] || fail "score-session pty ended rc=$rc (1=product exit!=0, 2=timeout, 3=crash on signal); see $slog"
python3 "$REPO_DIR/checks/score_hud.py" "$slog" || fail "score HUD not observable in the capture (see $slog)"
grep -qi 'panic' "$slog" && fail "score capture contains 'panic' (see $slog)"

# --- session 2: the game plays (status line, frame-to-frame redraw, no crash) ---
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
