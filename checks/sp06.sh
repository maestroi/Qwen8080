#!/bin/sh
# sp06 — ZX Spectrum plan M6: graphics complete. The gate: (1) drives
# `i8080 spectrum --graphics` under a pty with TERM=xterm-256color (the DCS
# sixel stream) and TERM=xterm-kitty (the APC protocol) via checks/pty_drive.py
# (Ctrl-] to end), and checks/graphics_decode.py (M6b's formal decoder, 5
# tests) decodes each captured stream back to pixels and compares with the
# headless screenshot — the transmitted picture equals the headless picture;
# the kitty APC's base64 path payload is read back with the independent
# reader (checks/png.py, via graphics_decode.py); (2) asserts the non---graphics
# run draws coloured text blocks (ANSI escapes in the capture); (3) pins the
# attribute byte on a crafted snapshot (the spec is hand-written intent,
# ground truth, not our output): a flashing cell swaps ink and paper 16
# frames apart, a bright cell stays bright green (0 255 0).
# Probe hook (lib.sh precedent): SP06_FRAMES miscounts the frames (a bad
# frame count) to prove the gate can fail.
# Evidence: .git/openloop-evidence/sp06.txt (+ sp06-g.png, sp06-six.txt,
# sp06-kit.txt, sp06-blocks.txt).
set -u
. "$(dirname "$0")/lib.sh"
MILE=sp06
export REPO_DIR
log=$(evidence_file sp06.txt)
: >"$log"
frames=${SP06_FRAMES:-300}   # probe hook: a bad frame count
SHOT=$EVIDENCE/sp06-g.png

bin=$(ensure_release) || fail "release build failed (see $log)"

# 1. The headless picture the graphics path must equal.
out=$("$bin" spectrum --headless --frames "$frames" --screenshot "$SHOT" 2>&1)
rc=$?
printf 'headless: rc=%s frames=%s %s\n' "$rc" "$frames" "$out" >>"$log"
[ $rc -eq 0 ] || fail "headless run exited $rc: $out"

# 2. The attribute byte, on a crafted snapshot (spec = hand-written intent).
# Cell (0,0) at 0x4000/0x5800: flashing, paper black, ink white (attr 0x87);
# cell (1,0): bright, paper and ink green (attr 0x6C). The loop program sits
# at 0x8000 (image offset 0x4000); the stack at 0x8100 restarts it via RETN.
python3 - "$FIXTURES/mksnap" <<'EOF'
import os, struct, sys
d = sys.argv[1]
os.makedirs(d, exist_ok=True)
ram = bytearray(49152)                 # image offset = address - 0x4000
ram[0] = 0x41                         # cell (0,0) display byte
ram[1] = 0xFF                         # cell (1,0): all ink
ram[0x1800] = 0x87                    # flash, paper 0, ink 7
ram[0x1801] = 0x6C                    # bright, paper 4, ink 4
ram[0x4000:0x4003] = bytes([0xC3, 0x00, 0x80])   # jp 8000h (loop)
ram[0x4100] = 0x00                    # stack at 0x8100 -> PC 0x8000
ram[0x4101] = 0x80
hdr = bytes([0]) + b"\x00" * 18 + bytes([0, 0]) + bytes([0, 0])
hdr += struct.pack("<H", 0x8100) + bytes([0, 7])
open(os.path.join(d, "attr.sna"), "wb").write(hdr + bytes(ram))
EOF
[ -s "$FIXTURES/mksnap/attr.sna" ] || fail "crafting attr.sna failed"
"$bin" spectrum "$FIXTURES/mksnap/attr.sna" --headless --frames 200 \
	--screenshot "$EVIDENCE/sp06-a1.png" >>"$log" 2>&1 \
	|| fail "attr run 1 failed"
"$bin" spectrum "$FIXTURES/mksnap/attr.sna" --headless --frames 216 \
	--screenshot "$EVIDENCE/sp06-a2.png" >>"$log" 2>&1 \
	|| fail "attr run 2 failed"
p1=$(python3 "$REPO_DIR/checks/px.py" "$EVIDENCE/sp06-a1.png" 48 48 2>>"$log")
p2=$(python3 "$REPO_DIR/checks/px.py" "$EVIDENCE/sp06-a2.png" 48 48 2>>"$log")
b1=$(python3 "$REPO_DIR/checks/px.py" "$EVIDENCE/sp06-a1.png" 56 48 2>>"$log")
printf 'attr cell0: %s / %s   bright cell: %s\n' "$p1" "$p2" "$b1" >>"$log"
if ! { { [ "$p1" = "0 0 0" ] && [ "$p2" = "215 215 215" ]; } \
	|| { [ "$p1" = "215 215 215" ] && [ "$p2" = "0 0 0" ]; }; }; then
	fail "the flashing cell does not swap ink and paper 16 frames apart ('$p1' vs '$p2')"
fi
[ "$b1" = "0 255 0" ] || fail "the bright cell is '$b1', not bright green (0 255 0)"

# 3. --graphics under sixel (TERM=xterm-256color) and kitty (APC).
printf 'sleep 7\nsend \x1d\n' | TERM=xterm-256color \
	python3 "$REPO_DIR/checks/pty_drive.py" "$EVIDENCE/sp06-six.txt" 8 -- \
	"$bin" spectrum --graphics >>"$log" 2>&1
rc=$?
printf 'sixel pty: rc=%s\n' "$rc" >>"$log"
[ $rc -eq 0 ] || fail "--graphics under sixel exited $rc (no DCS stream / no session)"
printf 'sleep 7\nsend \x1d\n' | TERM=xterm-kitty \
	python3 "$REPO_DIR/checks/pty_drive.py" "$EVIDENCE/sp06-kit.txt" 8 -- \
	"$bin" spectrum --graphics >>"$log" 2>&1
rc=$?
printf 'kitty pty: rc=%s\n' "$rc" >>"$log"
[ $rc -eq 0 ] || fail "--graphics under kitty exited $rc (no APC stream / no session)"

# The sixel stream decoded back to pixels must equal the headless screen
# (graphics_decode.py: the VT3xx decode, the letterbox factor divided out).
python3 "$REPO_DIR/checks/graphics_decode.py" \
	"$EVIDENCE/sp06-six.txt" "$SHOT" >>"$log" 2>&1 \
	|| fail "the sixel stream does not equal the headless screenshot (see $log)"

# The kitty APC's base64 payload names a PNG file; graphics_decode.py reads
# it back with the independent reader and compares it the same way.
python3 "$REPO_DIR/checks/graphics_decode.py" \
	"$EVIDENCE/sp06-kit.txt" "$SHOT" >>"$log" 2>&1 \
	|| fail "the kitty APC picture does not equal the headless screenshot (see $log)"

# 4. Without --graphics the screen is coloured text blocks (ANSI in capture).
printf 'sleep 7\nsend \x1d\n' | TERM=xterm-256color \
	python3 "$REPO_DIR/checks/pty_drive.py" \
	"$EVIDENCE/sp06-blocks.txt" 8 -- "$bin" spectrum >>"$log" 2>&1
rc=$?
printf 'blocks pty: rc=%s\n' "$rc" >>"$log"
[ $rc -eq 0 ] || fail "the text-block session exited $rc"
grep -q "$(printf '\033')\\[" "$EVIDENCE/sp06-blocks.txt" \
	|| fail "no coloured text blocks (no ANSI in the capture)"

pass
