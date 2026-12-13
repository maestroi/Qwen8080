#!/bin/sh
# M8: the host disk tool works on real images (ACCEPTANCE.md M8 / GOAL
# outcome 7's tool clause): `disk ls` lists files on a fresh image and on a
# real 22srcimg.zip image; `disk put`/`disk get` move files without booting;
# a missing or invalid file gives a one-line error, exit 1, never a panic.
# Red until M8 closes. Evidence: .git/openloop-evidence/cpm08.txt.
set -u
. "$(dirname "$0")/lib.sh"
MILE=cpm08
log=$(evidence_file cpm08.txt)
: >"$log"

bin=$(ensure_release) || fail "release build failed"
tst=$(fetch_fixture TST8080.COM https://altairclone.com/downloads/cpu_tests/TST8080.COM) \
	|| fail "fetch TST8080.COM"
zipdir=$(fetch_zip 22srcimg http://www.cpm.z80.de/download/22srcimg.zip) \
	|| fail "fetch 22srcimg.zip over http"
srcimg=$(find "$zipdir" -type f -size +100k | head -n 1)
[ -n "$srcimg" ] || fail "no real image inside 22srcimg.zip"

img=$REPO_DIR/fixtures/cpm08.img
rm -f "$img"
"$bin" mkdisk "$img" >>"$log" 2>&1 || fail "mkdisk failed"

# disk ls on the fresh image lists the tools.
out=$("$bin" disk ls "$img" 2>>"$log"); rc=$?
printf '%s\n' "$out" >>"$log"
[ "$rc" -eq 0 ] || fail "disk ls on a fresh image exited $rc"
printf '%s\n' "$out" | grep -q 'PIP' || fail "disk ls does not list PIP"

# disk ls on a real 22srcimg image lists files (256,256-byte IBM 3740).
[ "$(stat -c %s "$srcimg")" = 256256 ] || fail "22srcimg file is not 256256 bytes"
out=$("$bin" disk ls "$srcimg" 2>>"$log"); rc=$?
printf '%s\n' "$out" >>"$log"
[ "$rc" -eq 0 ] || fail "disk ls on the real image exited $rc"
[ -n "$out" ] || fail "disk ls on the real image listed nothing"

# put/get round-trip without booting.
"$bin" disk put "$img" "$tst" >>"$log" 2>&1 || fail "disk put failed"
got=$REPO_DIR/fixtures/cpm08-get.com
rm -f "$got"
"$bin" disk get "$img" TST8080.COM -o "$got" >>"$log" 2>&1 || fail "disk get failed"
cmp -s "$got" "$tst" || fail "round-tripped TST8080.COM differs from the original"

# Missing/invalid: one line, exit 1, no panic.
err=$("$bin" disk get "$img" NO-SUCH-FILE 2>&1); rc=$?
printf '%s\n' "$err" >>"$log"
[ "$rc" -eq 1 ] || fail "missing file exited $rc, want 1"
[ "$(printf '%s\n' "$err" | wc -l)" -eq 1 ] || fail "missing file error is not one line"
printf '%s' "$err" | grep -qi panic && fail "missing file error mentions panic"
err=$("$bin" disk ls "$REPO_DIR/fixtures/cpm08-no-such.img" 2>&1); rc=$?
printf '%s\n' "$err" >>"$log"
[ "$rc" -eq 1 ] || fail "missing image exited $rc, want 1"
[ "$(printf '%s\n' "$err" | wc -l)" -eq 1 ] || fail "missing image error is not one line"
printf '%s' "$err" | grep -qi panic && fail "missing image error mentions panic"
pass