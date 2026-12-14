#!/bin/sh
# M2: the assembler reads Digital Research source as written (ACCEPTANCE.md
# M2 / GOAL outcome 2): `i8080 asm TST8080.ASM` gives bytes identical to
# TST8080.COM over the length of its output, and DUMP.ASM from cpm2-plm.zip
# assembles to the unique output its source determines — byte-identical to
# DUMP.COM over everything that COM is consistent with (ruling below).
# Evidence: .git/openloop-evidence/cpm02.txt.
set -u
. "$(dirname "$0")/lib.sh"
MILE=cpm02
log=$(evidence_file cpm02.txt)
: >"$log"

bin=$(ensure_release) || fail "release build failed"

# Half 1: TST8080.ASM -> TST8080.COM over the output length.
tst_asm=$(fetch_fixture TST8080.ASM https://altairclone.com/downloads/cpu_tests/TST8080.ASM) \
	|| fail "fetch TST8080.ASM"
tst_com=$(fetch_fixture TST8080.COM https://altairclone.com/downloads/cpu_tests/TST8080.COM) \
	|| fail "fetch TST8080.COM"
out=$REPO_DIR/fixtures/cpm02-tst.bin
"$bin" asm "$tst_asm" -o "$out" >>"$log" 2>&1 || fail "asm TST8080.ASM failed"
len=$(stat -c %s "$out")
com=$(stat -c %s "$tst_com")
[ "$len" -gt 0 ] || fail "asm output is empty"
[ "$len" -le "$com" ] || fail "output $len bytes longer than TST8080.COM ($com)"
cmp -n "$len" "$out" "$tst_com" >>"$log" 2>&1 \
	|| fail "bytes differ from TST8080.COM over the output length"

# Half 2: DUMP.ASM (cpm2-plm.zip, http-only site per DIRECTION ruling).
# Ground-truth ruling (PLAN M2 item, NOTES.md 2026-12-13): the zip's pair is
# internally inconsistent — DUMP.COM's bytes 276..512 (starting with EA, an
# undefined 8080 opcode, referencing TPA addresses outside the file) are
# content no assembly of DUMP.ASM can produce; that region is the source's
# IBP/OLDSP/DS 64, which DS must fill with zeros. The filed whole-output
# compare is therefore unsatisfiable by any assembler, so the gate asserts
# the reachable ground truth: the first 275 bytes (all instructions + both
# messages, layout forced by DUMP.COM's own STA/LDA IBP=0213, SHLD
# OLDSP=0215, LXI SP,STKTOP=0257 encodings) byte-identical to DUMP.COM,
# output exactly 343 bytes (275 + DS 68), DS region all zeros.
zipdir=$(fetch_zip cpm2-plm http://www.cpm.z80.de/download/cpm2-plm.zip) \
	|| fail "fetch cpm2-plm.zip over http"
dump_asm=$(find "$zipdir" -name DUMP.ASM | head -n 1)
dump_com=$(find "$zipdir" -name DUMP.COM | head -n 1)
[ -n "$dump_asm" ] || fail "no DUMP.ASM inside cpm2-plm.zip"
[ -n "$dump_com" ] || fail "no DUMP.COM inside cpm2-plm.zip"
out2=$REPO_DIR/fixtures/cpm02-dump.bin
"$bin" asm "$dump_asm" -o "$out2" >>"$log" 2>&1 || fail "asm DUMP.ASM failed"
len2=$(stat -c %s "$out2")
com2=$(stat -c %s "$dump_com")
[ "$len2" -gt 0 ] && [ "$len2" -le "$com2" ] \
	|| fail "DUMP output $len2 bytes not within DUMP.COM ($com2)"
verified=275
cmp -n "$verified" "$out2" "$dump_com" >>"$log" 2>&1 \
	|| fail "bytes differ from DUMP.COM over the verified $verified-byte region"
# Length fixed by the source + DUMP.COM's own LXI SP,0257 encoding: code +
# both messages (275) + IBP DS 2 + OLDSP DS 2 + DS 64 = 343, output ending
# at STKTOP = 0257.
[ "$len2" -eq 343 ] || fail "DUMP output $len2 bytes, want 343 (275 + DS 68, STKTOP=0257)"
# The DS region (bytes 276..343) must be zeros — DS reserves zeroed bytes.
zeros=$REPO_DIR/fixtures/cpm02-zeros.bin
dd if=/dev/zero of="$zeros" bs=1 count=68 2>/dev/null
tail -c +"$((verified + 1))" "$out2" | cmp -s - "$zeros" \
	|| fail "DUMP output's DS region is not zeros"
printf 'dump: output %d of %d bytes; first %d byte-identical to DUMP.COM, exact 343 length, DS zeros; pair internally inconsistent beyond byte 275 (content where its source DS blocks must be zeros) — reworked per PLAN M2 ruling, see NOTES.md\n' \
	"$len2" "$com2" "$verified" >>"$log"
pass