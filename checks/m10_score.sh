#!/bin/sh
# M10 score observability (QA re-open): drive the real release
# `i8080 play games/invaders.bin` under a pty — coin, start, then a burst of
# shots while the fleet marches under the ship — and require the capture's
# score HUD (game rows 0-6, cols 0-17) to show a correct 0000 at play start
# AND to change during play. QA's finding was that hits landed while the HUD
# bytes stayed identical for 74.6s of fire; this check fails on that product.
# Evidence: .git/openloop-evidence/m10_score.txt (the raw capture).
set -u
. "$(dirname "$0")/lib.sh"
MILE=m10_score
log=$(evidence_file m10_score.txt)
( cd "$REPO_DIR" && cargo build --release ) >"$log" 2>&1 || fail "cargo build --release failed (see $log)"
[ -s "$REPO_DIR/games/invaders.bin" ] || fail "games/invaders.bin not built (M9 not done)"
python3 "$REPO_DIR/checks/pty_drive.py" "$log" 60 -- \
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
[ "$rc" -eq 0 ] || fail "pty session ended rc=$rc (1=product exit!=0, 2=timeout, 3=crash on signal); see $log"
python3 "$REPO_DIR/checks/score_hud.py" "$log" || fail "score HUD not observable in the capture (see $log)"
grep -qi 'panic' "$log" && fail "capture contains 'panic' (see $log)"
pass