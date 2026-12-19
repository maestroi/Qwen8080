#!/bin/sh
# sp03 — ZX Spectrum plan M3: tapes complete. The gate fetches Patrik Rak's
# z80test (REFERENCES.md URL, fixtures/ gitignored, never committed), pins the
# .tap block layout GOAL facts state (2-byte little-endian length, flag byte
# 0x00 header / 0xFF data, 17-byte header) on a fetched tape, runs the real
# product command on both taps and asserts the suite's own verdict `Result:
# all tests passed.` on screen (read with the ROM's charset via checks/text.py
# — the test program's output, ground truth, never this program's), then
# corrupts one checksum byte of a fetched tap and asserts the ROM's own
# `R Tape loading error` appears with no panic.
# Probe hook (lib.sh precedent): SP03_TAP points the run at a deliberately
# corrupted tape to prove the gate can fail.
# Evidence: .git/openloop-evidence/sp03.txt (+ sp03-layout.txt, sp03.png).
set -u
. "$(dirname "$0")/lib.sh"
MILE=sp03
log=$(evidence_file sp03.txt)
: >"$log"
SHOT=$EVIDENCE/sp03.png

bin=$(ensure_release) || fail "release build failed (see $log)"
d=$(fetch_zip z80test \
	https://github.com/raxoft/z80test/releases/download/v1.2a/z80test-1.2a.zip) \
	|| fail "cannot fetch z80test-1.2a.zip (REFERENCES.md)"
doc=$(find "$d" -name 'z80doc.tap' | head -1)
full=$(find "$d" -name 'z80full.tap' | head -1)
{ [ -n "$doc" ] && [ -n "$full" ]; } || fail "no z80doc.tap/z80full.tap in the fixture"
tap=${SP03_TAP:-$doc}   # probe hook: a deliberately corrupted tape
printf 'taps: %s\nz80full: %s\n' "$tap" "$full" >>"$log"

# 1. The block layout GOAL facts state, on the fetched tape's first block:
# 2-byte LE length, flag 0x00 (header), type byte 0-3.
xxd -l 16 "$tap" >"$EVIDENCE/sp03-layout.txt" 2>>"$log" || fail "xxd failed"
len=$(od -An -tx1 -N2 "$tap" | tr -d ' \n')
rev=$(printf '%s' "$len" | sed 's/\(..\)\(..\)/\2\1/')
len_dec=$(printf '%d' "0x$rev")
flag=$(od -An -tx1 -j2 -N1 "$tap" | tr -d ' \n')
type=$(od -An -tx1 -j3 -N1 "$tap" | tr -d ' \n')
printf 'first block: len=%s flag=%s type=%s\n' "$len" "$flag" "$type" >>"$log"
[ "$len_dec" -eq 19 ] || fail "first block length is $len_dec, not 19 (header+flag+checksum)"
[ "$flag" = 00 ] || fail "first block flag is '$flag', not 00 (header)"
[ "$type" -le 3 ] 2>/dev/null || fail "header type byte '$type' is not 0-3"

# 2. Both fetched taps end with the suite's own pass verdict on screen.
for f in "$tap" "$full"; do
	[ "$f" = "$tap" ] && frames=20000 || frames=60000
	out=$("$bin" spectrum "$f" --headless --frames "$frames" --screenshot "$SHOT" 2>&1)
	rc=$?
	printf 'run %s: rc=%s frames=%s %s\n' "$f" "$rc" "$frames" "$out" >>"$log"
	[ $rc -eq 0 ] || fail "spectrum $f exited $rc: $out"
	text=$(python3 "$REPO_DIR/checks/text.py" "$SHOT" 2>>"$log") \
		|| fail "text.py could not read the screen"
	printf '%s\n' "$text" | grep -q 'Result: all tests passed.' \
		|| fail "$f does not end 'Result: all tests passed.'"
done

# 3. A corrupted checksum gives the ROM's own error line, no panic.
bad=$FIXTURES/sp03/corrupt.tap
mkdir -p "$FIXTURES/sp03"
cp "$doc" "$bad"
# Flip one byte inside the first data block (past the 21-byte first block).
sz=$(wc -c <"$bad")
off=$(( sz / 2 ))
python3 - "$bad" "$off" <<'EOF'
import sys
p, off = sys.argv[1], int(sys.argv[2])
b = bytearray(open(p, "rb").read())
b[off] ^= 0xFF
open(p, "wb").write(bytes(b))
EOF
out=$("$bin" spectrum "$bad" --headless --frames 20000 --screenshot "$EVIDENCE/sp03-bad.png" 2>&1)
rc=$?
printf 'corrupt run: rc=%s %s\n' "$rc" "$out" >>"$log"
printf '%s\n' "$out" | grep -qi panic && fail "the corrupt tape made the product panic"
[ $rc -eq 0 ] || fail "spectrum on the corrupt tape exited $rc: $out"
text=$(python3 "$REPO_DIR/checks/text.py" "$EVIDENCE/sp03-bad.png" 2>>"$log") \
	|| fail "text.py could not read the corrupt-tape screen"
printf '%s\n' "$text" | grep -q 'R Tape loading error' \
	|| fail "the corrupt tape gives no 'R Tape loading error'"

pass
