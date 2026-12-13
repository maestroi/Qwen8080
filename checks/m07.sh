#!/bin/sh
# M7: `i8080 asm TST8080.ASM -o out.bin` outputs the same bytes as
# TST8080.COM (program 0100h-06C5h; the .COM is zero-padded to whole
# 128-byte records), and per-line bytes match TST8080.PRN (ACCEPTANCE.md M7).
# Fixtures: TST8080.ASM/.COM/.PRN from REFERENCES.md.
# Evidence: .git/openloop-evidence/m07.txt.
set -u
. "$(dirname "$0")/lib.sh"
MILE=m07
src=$(fetch_fixture TST8080.ASM https://altairclone.com/downloads/cpu_tests/TST8080.ASM) \
	|| fail "could not fetch TST8080.ASM"
com=$(fetch_fixture TST8080.COM https://altairclone.com/downloads/cpu_tests/TST8080.COM) \
	|| fail "could not fetch TST8080.COM"
prn=$(fetch_fixture TST8080.PRN https://altairclone.com/downloads/cpu_tests/TST8080.PRN) \
	|| fail "could not fetch TST8080.PRN"
out=$FIXTURES/m07-out.bin
rm -f "$out"
log=$(evidence_file m07.txt)
run_cli asm "$src" -o "$out" >"$log" 2>&1
rc=$?
[ "$rc" -eq 0 ] || fail "asm exited $rc (see $log)"
[ -s "$out" ] || fail "asm produced no output file"
python3 - "$out" "$com" "$prn" >>"$log" 2>&1 <<'EOF'
import re
import sys

out_path, com_path, prn_path = sys.argv[1:4]
out = open(out_path, "rb").read()
com = open(com_path, "rb").read()

# GOAL.md: the .COM is zero-padded to a whole 128-byte record.
padded = out + b"\0" * ((-len(out)) % 128)
cmp_ok = padded == com
print(f"zero-pad compare: {len(out)} bytes -> {len(padded)} padded; "
      f"{'MATCH' if cmp_ok else 'DIFFER'} vs TST8080.COM ({len(com)} bytes)")
if not cmp_ok:
    for i, (a, b) in enumerate(zip(padded, com)):
        if a != b:
            print(f"  first difference at {i:04X}h: out {a:02X} vs com {b:02X}")
            break

# Spot-check every listing line "ADDR B1B2.." against out.bin at ADDR-0100h.
checked = bad = 0
for line in open(prn_path, errors="replace"):
    m = re.match(r"\s*([0-9A-F]{4})\s+([0-9A-F]+)\s", line)
    if not m or len(m.group(2)) % 2:
        continue
    addr = int(m.group(1), 16)
    bts = bytes.fromhex(m.group(2))
    off = addr - 0x0100
    if off < 0 or off + len(bts) > len(out):
        print(f"  PRN {m.group(1)} outside program range")
        bad += 1
        continue
    if out[off:off + len(bts)] != bts:
        print(f"  MISMATCH at {m.group(1)}: PRN {m.group(2)} vs out "
              f"{out[off:off + len(bts)].hex().upper()}")
        bad += 1
    else:
        checked += 1
print(f"PRN spot-check: {checked} listing lines match, {bad} mismatches")
sys.exit(1 if (not cmp_ok or bad) else 0)
EOF
rc2=$?
[ "$rc2" -eq 0 ] || fail "byte comparison against TST8080.COM/.PRN failed (see $log)"
pass
