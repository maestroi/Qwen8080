#!/bin/sh
# sp02 — ZX Spectrum plan M2: type and run BASIC (the MVP). The gate runs the
# real product command (headless with a keys file) and asserts the GOAL.md
# verdict out of the pixels with the ROM's own charset (checks/text.py —
# ground truth, never this program's output): the screen text contains
# `HELLO` and the report `0 OK, 10:1`. Run 2 is the conventions battery:
# one key held across 40 frames (a typed key registers once, GOAL
# Conventions) and CAPS SHIFT+0 = DELETE erasing the mis-typed `0` — if
# DELETE did not work the line would be stored as 100 and the report would
# read `0 OK, 100:1`, so the same verdict pins the convention. SYMBOL SHIFT+P
# for `"` is exercised by both runs (the symbol-as-combo convention).
# Probe hook (lib.sh Z_FIXTURES precedent): SP02_KEYS points the main run at
# a deliberately wrong keys file (a wrong key) to prove the gate can fail.
# Evidence: .git/openloop-evidence/sp02.txt (+ sp02.png, sp02-conv.png).
set -u
. "$(dirname "$0")/lib.sh"
MILE=sp02
log=$(evidence_file sp02.txt)
: >"$log"
SHOT=$EVIDENCE/sp02.png
SHOT2=$EVIDENCE/sp02-conv.png
mkdir -p "$FIXTURES/sp02"

bin=$(ensure_release) || fail "release build failed (see $log)"

# The keys: `10 PRINT "HELLO"` ENTER RUN ENTER, frame-numbered press/release
# pairs (M2a's format); generous spacing, frames tuned per the standing ruling.
keys_main=$FIXTURES/sp02/keys-main.txt
keys_conv=$FIXTURES/sp02/keys-conv.txt
: >"$keys_main"
{
	printf '150 1 press\n160 1 release\n'
	printf '170 0 press\n180 0 release\n'
	printf '190 p press\n200 p release\n'          # P in K mode -> PRINT
	printf '210 space press\n220 space release\n'
	printf '230 symbol press\n240 p press\n250 p release\n260 symbol release\n'  # "
	printf '270 h press\n280 h release\n'
	printf '290 e press\n300 e release\n'
	printf '310 l press\n320 l release\n'
	printf '330 l press\n340 l release\n'
	printf '350 o press\n360 o release\n'
	printf '370 symbol press\n380 p press\n390 p release\n400 symbol release\n'  # "
	printf '410 enter press\n420 enter release\n' # store line 10
	printf '430 r press\n440 r release\n'         # R in K mode -> RUN
	printf '450 enter press\n460 enter release\n' # run
} >>"$keys_main"
# Run 2: hold `1` for 40 frames (registers once), type `0`, DELETE it
# (CAPS SHIFT+0), re-type `0`, then the same program.
{
	printf '150 1 press\n190 1 release\n'          # held 40 frames
	printf '200 0 press\n210 0 release\n'
	printf '220 caps press\n225 0 press\n230 0 release\n235 caps release\n' # DELETE
	printf '240 0 press\n250 0 release\n'
	printf '260 p press\n270 p release\n'
	printf '280 space press\n290 space release\n'
	printf '300 symbol press\n310 p press\n320 p release\n330 symbol release\n'
	printf '340 h press\n350 h release\n'
	printf '360 e press\n370 e release\n'
	printf '380 l press\n390 l release\n'
	printf '400 l press\n410 l release\n'
	printf '420 o press\n430 o release\n'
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

pass
