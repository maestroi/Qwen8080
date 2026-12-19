#!/bin/sh
# sp05 — ZX Spectrum plan M5: snapshots resume. The gate crafts small test
# files per GOAL's own formats (a .sna with its PC on the stack restarted via
# RETN, and a plain .z80 v1 — PC at bytes 6-7, compression bit clear, so
# exactly 49152 bytes follow the 30-byte header; the 0xFFFF-block structure
# is v2/v3-only per z80format.htm — the formats are the ground truth, not
# this program's output), runs each at boot and proves it ran from its saved
# PC by the border pixel it sets (checks/px.py: green, colour 4 — the palette
# checks/px.py pins), then gates the F2 round trip: F2 mid-Castaway writes a
# .z80 next to the tap and names it on one line, and loading that snapshot
# continues from the same moment (A and B at the same machine time: the save
# lands AFTER the load completes — .z80 carries no tape state, z80format.htm
# — inside the live game window with the hero held O, and a no-keys control
# proves the window moved so the diff clause can fail).
# Probe hooks (lib.sh precedent): SP05_SNA/SP05_Z80 point the runs at
# deliberately corrupted snapshots to prove the gate can fail.
# Evidence: .git/openloop-evidence/sp05.txt (+ sp05-sna.png, sp05-z80.png).
set -u
. "$(dirname "$0")/lib.sh"
MILE=sp05
log=$(evidence_file sp05.txt)
: >"$log"

bin=$(ensure_release) || fail "release build failed (see $log)"

# Craft the test snapshots into gitignored fixtures/mksnap/ per GOAL facts.
mkdir -p "$FIXTURES/mksnap"
python3 - "$FIXTURES/mksnap" <<'EOF'
import os, struct, sys
d = sys.argv[1]
# .sna: 27-byte header (I; HL' DE' BC' AF'; HL DE BC IY IX; interrupt; R;
# AF SP; interrupt mode; border) + 49152 bytes of RAM; PC on the stack,
# restarted with RETN. The program at 0x8000 sets the border green (4).
code = bytes([0x3E, 0x04, 0xD3, 0xFE, 0xC3, 0x00, 0x80])  # ld a,4; out(fe),a; jp 8000h
ram = bytearray(49152)
ram[0x4000:0x4000 + len(code)] = code          # 0x8000
ram[0x4100] = 0x00                              # stack at 0x8100 -> PC 0x8000
ram[0x4101] = 0x80
hdr = bytes([0]) + b"\x00" * 18 + bytes([0, 0]) + bytes([0, 0])
hdr += struct.pack("<H", 0x8100) + bytes([0, 7])
assert len(hdr) == 27, len(hdr)
open(os.path.join(d, "hello.sna"), "wb").write(hdr + bytes(ram))
# .z80 v1 (z80format.htm): 30-byte header, PC at bytes 6-7, byte-12 flags
# clear (compression bit 5 = 0), then the 48K PLAIN — exactly 49152 bytes,
# no block structure and no end marker (those are v2/v3 / compressed-only).
code = bytes([0x3E, 0x04, 0xD3, 0xFE, 0xC3, 0x00, 0xC0])  # border green; jp c000h
ram = bytearray(49152)
ram[0x8000:0x8000 + len(code)] = code           # 0xC000
hdr = bytearray(30)
struct.pack_into("<H", hdr, 6, 0xC000)
open(os.path.join(d, "hello.z80"), "wb").write(bytes(hdr) + bytes(ram))
EOF
[ -s "$FIXTURES/mksnap/hello.sna" ] && [ -s "$FIXTURES/mksnap/hello.z80" ] \
	|| fail "crafting the test snapshots failed"

# 1. Each crafted snapshot starts at its saved PC and sets the border green.
for ext in sna z80; do
	f=$FIXTURES/mksnap/hello.$ext
	[ "$ext" = sna ] && f=${SP05_SNA:-$f} || f=${SP05_Z80:-$f}
	out=$("$bin" spectrum "$f" --headless --frames 100 --screenshot "$EVIDENCE/sp05-$ext.png" 2>&1)
	rc=$?
	printf '%s run: rc=%s %s\n' "$ext" "$rc" "$out" >>"$log"
	[ $rc -eq 0 ] || fail "spectrum $f exited $rc: $out"
	rgb=$(python3 "$REPO_DIR/checks/px.py" "$EVIDENCE/sp05-$ext.png" 1 1 2>>"$log") \
		|| fail "px.py could not read the border"
	printf 'border (%s): %s\n' "$ext" "$rgb" >>"$log"
	[ "$rgb" = "0 215 0" ] || fail "the $ext snapshot did not run to its green border ('$rgb')"
done

# 2. The F2 round trip: mid-Castaway save, resume from the same moment.
d=$(fetch_zip castaway https://www.usebox.net/jjm/castaway/castaway.zip) \
	|| fail "cannot fetch castaway.zip (REFERENCES.md)"
tap=$(find "$d" -name 'castawy.tap' | head -1)
{ [ -n "$tap" ]; } || fail "no castawy.tap in the fixture"
saved=${tap%.tap}.z80
rm -f "$saved"
kdir=$FIXTURES/sp05
mkdir -p "$kdir"
# The save lands AFTER the load completes (the game's own screen is up from
# ~8955; .z80 carries no tape state, so a mid-load save cannot resume —
# z80format.htm) and inside the live window with the hero held O, so the
# resumed machine must reproduce the movement. The snapshot catches the
# state BEFORE frame 9100 runs, so resume frame j is original frame 9100+j-1:
# O at original 9101 is resume frame 2, and A (original frame 9107) and B
# (resume frame 8) land on the same machine time.
printf '9100 F2 press\n9101 O press\n' >"$kdir/keys.txt"
printf '2 O press\n' >"$kdir/keys-resume.txt"
: >"$kdir/keys-none.txt"
out=$("$bin" spectrum "$tap" --headless --frames 9107 --keys "$kdir/keys.txt" \
	--screenshot "$EVIDENCE/sp05-a.png" 2>&1)
rc=$?
printf 'save run: rc=%s %s\n' "$rc" "$out" >>"$log"
[ $rc -eq 0 ] || fail "save run exited $rc: $out"
[ -f "$saved" ] || fail "F2 left no $saved next to the tap"
printf '%s\n' "$out" | grep -q 'castawy.z80' || fail "the save run does not name the snapshot"
out=$("$bin" spectrum "$saved" --headless --frames 8 --keys "$kdir/keys-resume.txt" \
	--screenshot "$EVIDENCE/sp05-b.png" 2>&1)
rc=$?
printf 'resume run: rc=%s %s\n' "$rc" "$out" >>"$log"
[ $rc -eq 0 ] || fail "resume run exited $rc: $out"
n=$(python3 "$REPO_DIR/checks/png.py" diff "$EVIDENCE/sp05-a.png" "$EVIDENCE/sp05-b.png" 2>>"$log") \
	|| fail "png.py diff failed"
printf 'A vs B diff: %s\n' "$n" >>"$log"
[ "$n" -le 64 ] || fail "the resumed machine is not at the same moment ($n differing pixels)"
# The teeth: the live window moved — the same run without the O hold differs,
# so a frozen resume could not pass the clause above.
out=$("$bin" spectrum "$tap" --headless --frames 9107 --keys "$kdir/keys-none.txt" \
	--screenshot "$EVIDENCE/sp05-nok.png" 2>&1)
rc=$?
printf 'no-keys control: rc=%s %s\n' "$rc" "$out" >>"$log"
[ $rc -eq 0 ] || fail "no-keys control exited $rc: $out"
m=$(python3 "$REPO_DIR/checks/png.py" diff "$EVIDENCE/sp05-a.png" "$EVIDENCE/sp05-nok.png" 2>>"$log") \
	|| fail "png.py diff failed"
printf 'A vs no-keys diff: %s\n' "$m" >>"$log"
[ "$m" -gt 64 ] || fail "the save window is not live ($m differing pixels with and without O)"

pass
