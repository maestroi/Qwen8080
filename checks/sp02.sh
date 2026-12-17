#!/bin/sh
# sp02 — ZX Spectrum plan M2: type and run BASIC (the MVP). The gate runs the
# real product command (headless with a keys file) and asserts the GOAL.md
# verdict out of the pixels with the ROM's own charset (checks/text.py —
# ground truth, never this program's output): the screen text contains
# `HELLO` and the report `0 OK, 10:1`. Run 2 is the conventions battery:
# one key held across 3 frames (a typed key registers once, GOAL
# Conventions) and CAPS SHIFT+0 = DELETE erasing the mis-typed `0` — if
# DELETE did not work the line would be stored as 100 and the report would
# read `0 OK, 100:1`, so the same verdict pins the convention. SYMBOL SHIFT+P
# for `"` is exercised by both runs (the symbol-as-combo convention).
# Runs 3-4 (2026-12-17, QA reopen): LIST and the arrow keys. LIST is typed
# the way this ROM takes it — the K key in K mode (the ROM's own K-mode
# expansion: k -> LIST, l -> LET; probed out of the committed ROM) — and run
# 3 asserts the echoed line `10 PRINT "HELLO"` appears after RUN (the edit
# line is cleared by ENTER, so a read of the line is the echo). Run 4 types
# `123`, moves the cursor left twice (CAPS SHIFT+5, the left arrow per GOAL)
# and types `4`: the line reads `14K23` (the K prompt sits at the cursor),
# so `14` and `23` both appear; the right arrow (CAPS SHIFT+6) would leave
# `1234` and no `14`. Probe hooks (lib.sh Z_FIXTURES precedent): SP02_KEYS /
# SP02_LIST_KEYS / SP02_ARROW_KEYS point a run at a deliberately wrong keys
# file to prove the gate can fail.
# Evidence: .git/openloop-evidence/sp02.txt (+ sp02.png, sp02-conv.png,
# sp02-list.png, sp02-arrows.png).
set -u
. "$(dirname "$0")/lib.sh"
MILE=sp02
log=$(evidence_file sp02.txt)
: >"$log"
SHOT=$EVIDENCE/sp02.png
SHOT2=$EVIDENCE/sp02-conv.png
SHOT3=$EVIDENCE/sp02-list.png
SHOT4=$EVIDENCE/sp02-arrows.png
mkdir -p "$FIXTURES/sp02"

bin=$(ensure_release) || fail "release build failed (see $log)"

# The keys: `10 PRINT "HELLO"` ENTER RUN ENTER, frame-numbered press/release
# pairs (M2a's format); generous spacing, frames tuned per the standing ruling.
# Repair 2026-12-17 (LAST wins): the ROM stores typed letters as typed, so
# `HELLO` is typed with CAPS SHIFT chords (GOAL Conventions: shift is CAPS
# SHIFT) — plain letters store lowercase `hello` and the verdict never holds.
keys_main=$FIXTURES/sp02/keys-main.txt
keys_conv=$FIXTURES/sp02/keys-conv.txt
: >"$keys_main"
{
	printf '150 1 press\n160 1 release\n'
	printf '170 0 press\n180 0 release\n'
	printf '190 p press\n200 p release\n'          # P in K mode -> PRINT
	printf '210 space press\n220 space release\n'
	printf '230 symbol press\n240 p press\n250 p release\n260 symbol release\n'  # "
	printf '270 caps+h press\n280 caps+h release\n'
	printf '290 caps+e press\n300 caps+e release\n'
	printf '310 caps+l press\n320 caps+l release\n'
	printf '330 caps+l press\n340 caps+l release\n'
	printf '350 caps+o press\n360 caps+o release\n'
	printf '370 symbol press\n380 p press\n390 p release\n400 symbol release\n'  # "
	printf '410 enter press\n420 enter release\n' # store line 10
	printf '430 r press\n440 r release\n'         # R in K mode -> RUN
	printf '450 enter press\n460 enter release\n' # run
} >>"$keys_main"
# Run 2: hold `1` across 3 frames (registers once), type `0`, DELETE it
# (CAPS SHIFT+0), re-type `0`, then the same program.
# Repair 2026-12-17 (LAST wins): a 40-frame hold is wrong — the ROM's own
# auto-repeat re-types `1` three times in 40 frames (M2a's 60-frame probe:
# five PRINTs), so the line stored is 1110 and the report reads 110:1/100:1;
# GOAL's wording is "held just long enough for the ROM to see it once" — a
# 3-frame hold registers once and stays below the first auto-repeat.
{
	printf '150 1 press\n153 1 release\n'          # held 3 frames
	printf '200 0 press\n210 0 release\n'
	printf '220 caps press\n225 0 press\n230 0 release\n235 caps release\n' # DELETE
	printf '240 0 press\n250 0 release\n'
	printf '260 p press\n270 p release\n'
	printf '280 space press\n290 space release\n'
	printf '300 symbol press\n310 p press\n320 p release\n330 symbol release\n'
	printf '340 caps+h press\n350 caps+h release\n'
	printf '360 caps+e press\n370 caps+e release\n'
	printf '380 caps+l press\n390 caps+l release\n'
	printf '400 caps+l press\n410 caps+l release\n'
	printf '420 caps+o press\n430 caps+o release\n'
	printf '440 symbol press\n450 p press\n460 p release\n470 symbol release\n'
	printf '480 enter press\n490 enter release\n'
	printf '500 r press\n510 r release\n'
	printf '520 enter press\n530 enter release\n'
} >>"$keys_conv"

# Main run: the GOAL verdict, read with the ROM's charset.
keys=${SP02_KEYS:-$keys_main}   # probe hook: a deliberately wrong keys file
out=$("$bin" spectrum --headless --frames 600 --keys "$keys" --screenshot "$SHOT" 2>&1)
rc=$?
printf 'main run: rc=%s keys=%s %s\n' "$rc" "$keys" "$out" >>"$log"
[ $rc -eq 0 ] || fail "spectrum exited $rc: $out"
[ "$(python3 "$REPO_DIR/checks/png.py" info "$SHOT" 2>>"$log")" = 352x288 ] \
	|| fail "screenshot is not the 352x288 screen-plus-border"
text=$(python3 "$REPO_DIR/checks/text.py" "$SHOT" 2>>"$log") \
	|| fail "text.py could not read the screen"
printf 'main text:\n%s\n' "$text" >>"$log"
printf '%s\n' "$text" | grep -q 'HELLO' || fail "the screen text has no HELLO"
printf '%s\n' "$text" | grep -q '0 OK, 10:1' || fail "the screen text has no '0 OK, 10:1' report"

# Conventions run: held key registers once + DELETE — the same verdict.
out=$("$bin" spectrum --headless --frames 700 --keys "$keys_conv" --screenshot "$SHOT2" 2>&1)
rc=$?
printf 'conv run: rc=%s %s\n' "$rc" "$out" >>"$log"
[ $rc -eq 0 ] || fail "conventions run exited $rc: $out"
text=$(python3 "$REPO_DIR/checks/text.py" "$SHOT2" 2>>"$log") \
	|| fail "text.py could not read the conventions screen"
printf 'conv text:\n%s\n' "$text" >>"$log"
printf '%s\n' "$text" | grep -q 'HELLO' || fail "conventions: the screen text has no HELLO"
printf '%s\n' "$text" | grep -q '0 OK, 10:1' \
	|| fail "conventions: no '0 OK, 10:1' (held key or DELETE broke the line)"

# Run 3: LIST — the K key in K mode (this ROM's K-mode expansion: k -> LIST),
# ENTER; the echoed program line must appear (the edit line was cleared by
# the first ENTER, so a read of it is the echo).
keys_list=$FIXTURES/sp02/keys-list.txt
cp "$keys_main" "$keys_list"
{
	printf '470 k press\n480 k release\n'   # K in K mode -> LIST
	printf '490 enter press\n500 enter release\n'
} >>"$keys_list"
keys=${SP02_LIST_KEYS:-$keys_list}   # probe hook: a wrong key for LIST
out=$("$bin" spectrum --headless --frames 700 --keys "$keys" --screenshot "$SHOT3" 2>&1)
rc=$?
printf 'list run: rc=%s keys=%s %s\n' "$rc" "$keys" "$out" >>"$log"
[ $rc -eq 0 ] || fail "list run exited $rc: $out"
text=$(python3 "$REPO_DIR/checks/text.py" "$SHOT3" 2>>"$log") \
	|| fail "text.py could not read the list screen"
printf 'list text:\n%s\n' "$text" >>"$log"
printf '%s\n' "$text" | grep -Eq '10 PRINT +"HELLO"' \
	|| fail "LIST did not echo the stored line '10 PRINT \"HELLO\"'"

# Run 4: the arrow keys — CAPS SHIFT+5/6/7/8 per GOAL. `123`, left twice
# (CAPS SHIFT+5), `4`: the cursor sits between the 1 and the 4's neighbours,
# so the line reads 14<cursor>23; the right arrow (CAPS SHIFT+6) would leave
# `1234` with no `14`.
keys_arrow=$FIXTURES/sp02/keys-arrows.txt
{
	printf '150 1 press\n160 1 release\n'
	printf '170 2 press\n180 2 release\n'
	printf '190 3 press\n200 3 release\n'
	printf '210 caps+5 press\n220 caps+5 release\n'   # left arrow
	printf '230 caps+5 press\n240 caps+5 release\n'   # left arrow
	printf '250 4 press\n260 4 release\n'
} >"$keys_arrow"
keys=${SP02_ARROW_KEYS:-$keys_arrow}   # probe hook: the right arrow
out=$("$bin" spectrum --headless --frames 400 --keys "$keys" --screenshot "$SHOT4" 2>&1)
rc=$?
printf 'arrow run: rc=%s keys=%s %s\n' "$rc" "$keys" "$out" >>"$log"
[ $rc -eq 0 ] || fail "arrow run exited $rc: $out"
text=$(python3 "$REPO_DIR/checks/text.py" "$SHOT4" 2>>"$log") \
	|| fail "text.py could not read the arrows screen"
printf 'arrow text:\n%s\n' "$text" >>"$log"
printf '%s\n' "$text" | grep -q '14' || fail "the left arrow did not move the cursor (no '14')"
printf '%s\n' "$text" | grep -q '23' || fail "the left arrow did not move the cursor (no '23')"

pass
