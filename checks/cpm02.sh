#!/bin/sh
# M2: the assembler reads Digital Research source as written (ACCEPTANCE.md
# M2 / GOAL outcome 2): `i8080 asm TST8080.ASM` gives bytes identical to
# TST8080.COM over the length of its output, and DUMP.ASM from cpm2-plm.zip
# gives a DUMP.COM prefix (the rest being CP/M's 128-byte record padding).
# Red until M2 closes — the DUMP.ASM half needs DRR syntax (! separators,
# if/else/endif, mod/shl/shr, `$`, title, label-alone lines).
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
cmp -n "$len2" "$out2" "$dump_com" >>"$log" 2>&1 \
	|| fail "bytes differ from DUMP.COM over the output length"
# GOAL outcome 2: the output ends within DUMP.COM's last 128-byte record;
# the remainder of that record is CP/M's record padding.
gap=$((com2 - len2))
[ "$gap" -lt 128 ] || fail "output ends $gap bytes before DUMP.COM's end (> one record)"
printf 'dump: output %d of %d bytes, padding gap %d\n' "$len2" "$com2" "$gap" >>"$log"
pass