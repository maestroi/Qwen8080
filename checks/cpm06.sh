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

# The produced DUMP.COM matches the shipped one (M2 rule: prefix over the
# output length, remainder of the last record is padding).
got=$REPO_DIR/fixtures/cpm06-dump.com
rm -f "$got"
( cd "$REPO_DIR" && "$bin" disk get "$img" DUMP.COM -o "$got" ) >>"$log" 2>&1 \
	|| fail "disk get DUMP.COM failed"
len=$(stat -c %s "$got" 2>/dev/null || echo 0)
com=$(stat -c %s "$dump_com")
[ "$len" -gt 0 ] && [ "$len" -le "$com" ] || fail "produced DUMP.COM $len bytes, shipped $com"
cmp -n "$len" "$got" "$dump_com" >>"$log" 2>&1 \
	|| fail "produced DUMP.COM differs from the shipped one"
gap=$((com - len))
[ "$gap" -lt 128 ] || fail "produced DUMP.COM ends $gap bytes before the shipped end"
pass