#!/bin/sh
# sp01 — ZX Spectrum plan M1: the machine switches on, complete. The gate
# proves the picture is the ROM's OWN copyright screen, ground truth the
# committed ROM (never this program's output): the hash pin on roms/48.rom,
# the headless boot exiting 0, the 352x288 screen-plus-border PNG, the
# border white — colour 7, what the ROM's display-init `ld a,07; out (fe),a`
# at 0x11CC prints (the only border write in the first 100 frames; the
# [from memory] black-border claim is refuted by the hash-verified ROM,
# ruled in DIRECTION) — the screen paper white, and the bottom line
# `© 1982 Sinclair Research Ltd` read out of the pixels with the ROM's own
# character set (checks/text.py decodes against roms/48.rom @0x3D00).
# Evidence: .git/openloop-evidence/sp01.txt (+ sp01.png, the frame).
set -u
. "$(dirname "$0")/lib.sh"
MILE=sp01
log=$(evidence_file sp01.txt)
: >"$log"
SHOT="$EVIDENCE/sp01.png"

# 1. The committed ROM is the ground truth: its hash must match.
rom_hash=$(sha256sum "$REPO_DIR/roms/48.rom" 2>/dev/null | cut -d' ' -f1)
printf 'rom sha256: %s\n' "$rom_hash" >>"$log"
[ "$rom_hash" = d55daa439b673b0e3f5897f99ac37ecb45f974d1862b4dadb85dec34af99cb42 ] \
	|| fail "roms/48.rom hash is '$rom_hash', not the committed ROM's"

# 2. Build from current source (never trust a stale binary), run the boot.
bin=$(ensure_release) || fail "release build failed (see $log)"
out=$("$bin" spectrum --headless --frames 100 --screenshot "$SHOT" 2>&1)
rc=$?
printf 'boot: rc=%s %s\n' "$rc" "$out" >>"$log"
[ $rc -eq 0 ] || fail "spectrum boot exited $rc: $out"

# 3. The PNG is screen-plus-border (256x192 inside a 48px border).
size=$(python3 "$REPO_DIR/checks/png.py" info "$SHOT" 2>>"$log")
printf 'png info: %s\n' "$size" >>"$log"
[ "$size" = 352x288 ] \
	|| fail "screenshot is '$size', not the 352x288 screen-plus-border"

# 4. The border is white — colour 7 — at all four corners.
for xy in "2 2" "349 2" "2 285" "349 285"; do
	set -- $xy
	rgb=$(python3 "$REPO_DIR/checks/px.py" "$SHOT" "$1" "$2" 2>>"$log") \
		|| fail "px.py could not read border ($1,$2)"
	printf 'border (%s,%s): %s\n' "$1" "$2" "$rgb" >>"$log"
	[ "$rgb" = "215 215 215" ] \
		|| fail "border pixel ($1,$2) is '$rgb', not white (colour 7)"
done

# 5. The screen paper is white — a blank spot away from the bottom line.
rgb=$(python3 "$REPO_DIR/checks/px.py" "$SHOT" 176 144 2>>"$log") \
	|| fail "px.py could not read the screen paper"
printf 'screen paper (176,144): %s\n' "$rgb" >>"$log"
[ "$rgb" = "215 215 215" ] || fail "screen paper is '$rgb', not white"

# 6. The bottom line, read out with the ROM's own character set.
text=$(python3 "$REPO_DIR/checks/text.py" "$SHOT" 2>>"$log") \
	|| fail "text.py could not read the screen"
bottom=$(printf '%s\n' "$text" | tail -n 1)
printf 'bottom line: %s\n' "$bottom" >>"$log"
[ "$bottom" = "© 1982 Sinclair Research Ltd" ] \
	|| fail "bottom line is '$bottom', not the ROM's copyright string"

pass
