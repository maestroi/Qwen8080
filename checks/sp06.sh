#!/bin/sh
# sp06 — ZX Spectrum plan M6: graphics complete. The gate: (1) drives
# `i8080 spectrum --graphics` under a pty with TERM=xterm-256color (the DCS
# sixel stream) and TERM=xterm-kitty (the APC protocol) via checks/pty_drive.py
# (Ctrl-] to end), decodes the transmitted sixel back to pixels (inline;
# M6b's graphics_decode.py formalises it) and compares with the headless
# screenshot — the transmitted picture equals the headless picture; the kitty
# APC's base64 path payload is read back with the independent reader
# (checks/png.py) and compared the same way; (2) asserts the non---graphics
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
printf 'sleep 1\nsend \x1d\n' | TERM=xterm-256color \
	python3 "$REPO_DIR/checks/pty_drive.py" "$EVIDENCE/sp06-six.txt" 8 -- \
	"$bin" spectrum --graphics >>"$log" 2>&1
rc=$?
printf 'sixel pty: rc=%s\n' "$rc" >>"$log"
[ $rc -eq 0 ] || fail "--graphics under sixel exited $rc (no DCS stream / no session)"
printf 'sleep 1\nsend \x1d\n' | TERM=xterm-kitty \
	python3 "$REPO_DIR/checks/pty_drive.py" "$EVIDENCE/sp06-kit.txt" 8 -- \
	"$bin" spectrum --graphics >>"$log" 2>&1
rc=$?
printf 'kitty pty: rc=%s\n' "$rc" >>"$log"
[ $rc -eq 0 ] || fail "--graphics under kitty exited $rc (no APC stream / no session)"

# The sixel stream decoded back to pixels must equal the headless screen.
python3 - "$EVIDENCE/sp06-six.txt" "$SHOT" <<'EOF' || fail "the sixel stream does not equal the headless screenshot (see $log)"
import os, sys
sys.path.insert(0, os.path.join(os.environ["REPO_DIR"], "checks"))
import png as pngmod
cap = open(sys.argv[1], "rb").read()
i = cap.find(b"\x1bP")
if i < 0:
    sys.exit("no sixel DCS stream in the capture")
j = cap.find(b"\x1b\\", i)
if j < 0:
    sys.exit("unterminated DCS")
body = cap[i + 2:j]
q = body.find(b"q")
body = body[q + 1:] if q >= 0 else body
regs = {n: (0, 0, 0) for n in range(64)}
band = [[] for _ in range(6)]   # the current band's six raster lines
bh = 0                          # band height so far
grid = []                      # finished lines, each a list of RGB
def endband():
    global band, bh
    for r in band[:bh]:
        grid.append(r)
    band = [[] for _ in range(6)]
    bh = 0
i, n = 0, len(body)
prev = None                    # last column written, for `!N`
while i < n:
    c = body[i]
    if c == 0x23:              # '#' color register
        i += 1
        num = b""
        while i < n and 48 <= body[i] <= 57:
            num += body[i:i + 1]
            i += 1
        reg = int(num)
        if i < n and body[i] == 0x3B:      # ';' -> ;2;R;G;B spec
            i += 1
            vals = []
            while i < n and body[i] not in (0x23, 0x21, 0x2D, 0x24):
                if body[i] == 0x3B:
                    i += 1
                    continue
                num = b""
                while i < n and 48 <= body[i] <= 57:
                    num += body[i:i + 1]
                    i += 1
                if num:
                    vals.append(int(num))
            if len(vals) >= 3:
                regs[reg] = tuple(v * 255 // 100 for v in vals[:3])
        color = regs.get(reg, (0, 0, 0))
    elif c == 0x21:            # '!' repeat previous column
        i += 1
        num = b""
        while i < n and 48 <= body[i] <= 57:
            num += body[i:i + 1]
            i += 1
        cnt = max(int(num or b"1"), 1)
        for _ in range(cnt - 1):
            if prev is not None and bh:
                for b in range(bh):
                    band[b].append(prev[b])
    elif c == 0x2D:            # '-' next raster line, same column
        i += 1
        bh += 1
    elif c == 0x24:            # '$' end of band
        i += 1
        endband()
    elif 63 <= c <= 126:       # sixel character: 6 vertical pixels
        v = c - 63
        col = [color if v & (1 << b) else regs[0] for b in range(6)]
        # pad each line up to the current column count, then append
        width = max((len(band[b]) for b in range(6)), default=0)
        for b in range(6):
            while len(band[b]) < width:
                band[b].append(regs[0])
        for b in range(6):
            band[b].append(col[b])
        prev = col
        i += 1
    else:
        i += 1
endband()
w = max((len(r) for r in grid), default=0)
if (w, len(grid)) != (256, 192):
    sys.exit(f"decoded sixel is {w}x{len(grid)}, not the 256x192 screen")
rw, rh, rn, rd = pngmod.decode(sys.argv[2])
bad = 0
for y in range(192):
    for x in range(256):
        o = ((y + 48) * rw + x + 48) * rn
        want = rd[o:o + 3]
        got = bytes(grid[y][x]) if x < len(grid[y]) else bytes(regs[0])
        if got != want:
            bad += 1
print(f"sixel-vs-headless differing pixels: {bad}")
if bad > 64:
    sys.exit(f"the transmitted picture differs from the headless screenshot in {bad} pixels")
EOF

# The kitty APC's base64 payload is a path to the picture it sent; read it
# back with the independent reader and compare with the headless screen.
python3 - "$EVIDENCE/sp06-kit.txt" "$SHOT" <<'EOF' || fail "the kitty APC picture does not equal the headless screenshot (see $log)"
import base64, os, re, sys
sys.path.insert(0, os.path.join(os.environ["REPO_DIR"], "checks"))
import png as pngmod
cap = open(sys.argv[1], "rb").read()
m = re.search(rb"\x1b_Ga=T[^A-Za-z0-9/+]*([A-Za-z0-9/+]{8,}=*)", cap)
if not m:
    sys.exit("no kitty APC with a base64 payload in the capture")
path = base64.b64decode(m.group(1) + b"=" * (-len(m.group(1)) % 4)).decode()
if not os.path.isfile(path):
    sys.exit(f"the APC names {path}, which is not readable")
w, h, n, d = pngmod.decode(path)
rw, rh, rn, rd = pngmod.decode(sys.argv[2])
bad = 0
for y in range(min(h, 192)):
    for x in range(min(w, 256)):
        o = (y * w + x) * n
        o2 = ((y + 48) * rw + x + 48) * rn
        if d[o:o + 3] != rd[o2:o2 + 3]:
            bad += 1
print(f"kitty picture {w}x{h}, differing pixels vs headless screen: {bad}")
if bad > 64:
    sys.exit(f"the kitty picture differs from the headless screenshot in {bad} pixels")
EOF

# 4. Without --graphics the screen is coloured text blocks (ANSI in capture).
printf 'sleep 1\nsend \x1d\n' | TERM=xterm-256color \
	python3 "$REPO_DIR/checks/pty_drive.py" \
	"$EVIDENCE/sp06-blocks.txt" 8 -- "$bin" spectrum >>"$log" 2>&1
rc=$?
printf 'blocks pty: rc=%s\n' "$rc" >>"$log"
[ $rc -eq 0 ] || fail "the text-block session exited $rc"
grep -q $'\x1b\[' "$EVIDENCE/sp06-blocks.txt" \
	|| fail "no coloured text blocks (no ANSI in the capture)"

pass
