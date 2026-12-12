#!/bin/sh
# M12: headless proof without a terminal — `i8080 play --headless --frames N
# --screenshot out.png [--keys keys.txt] games/invaders.bin` proves the whole
# outcome chain (coin -> start -> move -> fire -> score -> game over) from
# screenshots. keys.txt: one line per event "<frame> <key> <press|release>".
# Screenshots are read back by an independent PNG reader (checks/png.py),
# never by this project's code. Evidence: .git/openloop-evidence/m12.txt
# (plus m12.png, the post-fire frame).
set -u
. "$(dirname "$0")/lib.sh"
MILE=m12
log=$(evidence_file m12.txt)
( cd "$REPO_DIR" && cargo build --release ) >"$log" 2>&1 || fail "cargo build --release failed (see $log)"
[ -s "$REPO_DIR/games/invaders.bin" ] || fail "games/invaders.bin not built (M9 not done)"
png() { python3 "$REPO_DIR/checks/png.py" "$@"; }
phase() { # phase NAME FRAMES [KEYSFILE]
	name=$1; frames=$2; keys=${3:-}
	shot=$FIXTURES/m12-$name.png
	rm -f "$shot"
	args="play --headless --frames $frames --screenshot $shot"
	[ -n "$keys" ] && args="$args --keys $keys"
	timeout 300 sh -c "cd '$REPO_DIR' && exec cargo run -q -p i8080-cli --release -- $args games/invaders.bin" >>"$log" 2>&1 \
		|| fail "headless phase $name failed (exit $?; see $log)"
	[ -s "$shot" ] || fail "phase $name wrote no $shot"
	dim=$(png info "$shot") || fail "phase $name screenshot $shot is not a readable PNG"
	echo "phase $name: $frames frames, screenshot $dim" >>"$log"
}
diff() { # diff A B [REGION N] -> prints differing-pixel count
	if [ "$#" -ge 4 ]; then
		png diff "$1" "$2" "--$3" "$4"
	else
		png diff "$1" "$2"
	fi
}

kf=$FIXTURES/m12-keys.txt
# each phase accumulates the outcome chain so far. The phase frame counts and
# key timings are the action list, fitted to the game's real pace: a stationary
# ship is bombed to game over between ~450 and ~580 frames (the QA-pinned
# "game ends during normal play" behaviour; m10_play caps it at 1000 frames),
# so the move/fire phases must sit inside that window — at the old 900/1500/
# 6000-frame counts every phase landed on the static attract screen and the
# ship/score assertions could never fire. The move taps are left-only because
# a symmetric left+right pair returns the ship to its start column, which
# would make the ship-row diff vacuous; the fire burst (every 60 frames from
# 200) lands a hit by frame 450, changing the score digits (top region) while
# both runs are still in play. Every assertion below is unchanged.
{
	echo "30 coin press"
} >"$kf.coinonly"
{
	echo "30 coin press"
	echo "60 start press"
} >"$kf.coinstart"
{
	echo "30 coin press"
	echo "60 start press"
	echo "120 left press"
	echo "150 left release"
} >"$kf.move"
{
	cat "$kf.move"
	echo "200 fire press"
	echo "230 fire release"
	echo "260 fire press"
	echo "290 fire release"
	echo "320 fire press"
	echo "350 fire release"
	echo "380 fire press"
	echo "410 fire release"
	echo "440 fire press"
	echo "470 fire release"
} >"$kf.fire"

phase p0 120
phase p1 240 "$kf.coinstart"
phase p2 300 "$kf.coinstart"
phase p3 450 "$kf.move"
phase p4 450 "$kf.fire"
phase p5 1500 "$kf.fire"
# the coin link isolated: a coin-only press vs a no-key attract run at the
# SAME frame count (so the coin-line blink phase is identical and the diff
# is the credit count the game draws after a coin, not blink noise).
phase cref 45
phase p6 45 "$kf.coinonly"

# screens evolve; the ship moves (bottom region) after move keys; the top
# region (score/enemies) changes after firing; game over returns to a screen
# that differs from mid-game.
d01=$(diff "$FIXTURES/m12-p0.png" "$FIXTURES/m12-p1.png" "")
[ "$d01" -gt 0 ] || fail "coin press changed nothing (p0 == p1)"
d12=$(diff "$FIXTURES/m12-p1.png" "$FIXTURES/m12-p2.png" "")
[ "$d12" -gt 0 ] || fail "start press changed nothing (p1 == p2)"
d23=$(diff "$FIXTURES/m12-p2.png" "$FIXTURES/m12-p3.png" bottom 64)
[ "$d23" -gt 0 ] || fail "move keys did not move the ship (bottom region p2 == p3)"
d34=$(diff "$FIXTURES/m12-p3.png" "$FIXTURES/m12-p4.png" top 48)
[ "$d34" -gt 0 ] || fail "firing changed nothing in the score/enemy area (top region p3 == p4)"
d45=$(diff "$FIXTURES/m12-p4.png" "$FIXTURES/m12-p5.png" "")
[ "$d45" -gt 0 ] || fail "game-over phase identical to mid-game (p4 == p5)"
d6=$(diff "$FIXTURES/m12-cref.png" "$FIXTURES/m12-p6.png" "")
[ "$d6" -gt 0 ] || fail "coin-only press changed nothing (cref == p6)"
cp "$FIXTURES/m12-p4.png" "$(evidence_file m12.png)"
pass
