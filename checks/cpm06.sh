#!/bin/sh
# M6: CP/M's own tools work on the machine (ACCEPTANCE.md M6 / GOAL outcome
# 5): at A>, `ASM DUMP` then `LOAD DUMP` produce a DUMP.COM that matches the
# shipped DUMP.COM the same way as M2 (bytes over the output length, the rest
# record padding), and `DUMP DUMP.COM` prints its hex. Red until M6 closes.
# Evidence: .git/openloop-evidence/cpm06.txt.
set -u
. "$(dirname "$0")/lib.sh"
MILE=cpm06
log=$(evidence_file cpm06.txt)
: >"$log"

bin=$(ensure_release) || fail "release build failed"
zipdir=$(fetch_zip cpm2-plm http://www.cpm.z80.de/download/cpm2-plm.zip) \
	|| fail "fetch cpm2-plm.zip over http"
dump_asm=$(find "$zipdir" -name DUMP.ASM | head -n 1)
dump_com=$(find "$zipdir" -name DUMP.COM | head -n 1)
[ -n "$dump_asm" ] && [ -n "$dump_com" ] || fail "DUMP.ASM/DUMP.COM not in cpm2-plm.zip"

img=$REPO_DIR/fixtures/cpm06.img
rm -f "$img"
"$bin" mkdisk "$img" >>"$log" 2>&1 || fail "mkdisk failed"
( cd "$(dirname "$dump_asm")" && "$bin" disk put "$img" DUMP.ASM ) >>"$log" 2>&1 \
	|| fail "disk put DUMP.ASM failed"

# ASM DUMP, LOAD DUMP, DUMP DUMP.COM at the prompt.
keys=$REPO_DIR/fixtures/cpm06-keys.txt
printf '100 ASM DUMP\n100 \n100 LOAD DUMP\n100 \n100 DUMP DUMP.COM\n100 \n' >"$keys"
out=$(timeout 600 "$bin" boot --headless --keys "$keys" --until 'A>' "$img" 2>>"$log")
rc=$?
printf '%s\n' "$out" >>"$log"
[ "$rc" -eq 0 ] || fail "headless ASM/LOAD/DUMP run exited $rc"
printf '%s\n' "$out" | grep -Eq '^[0-9A-Fa-f]{2,4}[ :]?[0-9A-Fa-f]{2}' \
	|| fail "DUMP DUMP.COM printed no hex lines"

# The produced DUMP.COM matches the shipped one per M2's ruled truth (the
# zip pair is internally inconsistent beyond byte 275 — see checks/cpm02.sh
# and NOTES.md): first 275 bytes identical to DUMP.COM, the 343-byte output
# record-aligned on the image (3 records = 384 bytes), DS region and record
# padding all zeros.
got=$REPO_DIR/fixtures/cpm06-dump.com
rm -f "$got"
( cd "$REPO_DIR" && "$bin" disk get "$img" DUMP.COM -o "$got" ) >>"$log" 2>&1 \
	|| fail "disk get DUMP.COM failed"
len=$(stat -c %s "$got" 2>/dev/null || echo 0)
[ "$len" -eq 384 ] || fail "produced DUMP.COM $len bytes, want 384 (343-byte output record-aligned)"
verified=275
cmp -n "$verified" "$got" "$dump_com" >>"$log" 2>&1 \
	|| fail "produced DUMP.COM differs from the shipped one over the verified $verified-byte region"
zeros=$REPO_DIR/fixtures/cpm06-zeros.bin
dd if=/dev/zero of="$zeros" bs=1 count=$((len - verified)) 2>/dev/null
tail -c +"$((verified + 1))" "$got" | cmp -s - "$zeros" \
	|| fail "produced DUMP.COM's DS/padding region is not zeros"
printf 'dump: produced %d bytes (343-byte output record-aligned); first %d byte-identical to DUMP.COM, DS+padding zeros; whole-file compare unsatisfiable per M2 ruling — see NOTES.md\n' \
	"$len" "$verified" >>"$log"
pass