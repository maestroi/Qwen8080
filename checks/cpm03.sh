#!/bin/sh
# M3: `i8080 mkdisk cpm.img` writes a new bootable 256,256-byte 8" IBM 3740
# image; rerunning without --force gives a one-line error, exit 1, and never
# overwrites (ACCEPTANCE.md M3 / GOAL "An existing file is never overwritten
# without --force"). Red until M3 closes. Evidence: cpm03.txt.
set -u
. "$(dirname "$0")/lib.sh"
MILE=cpm03
log=$(evidence_file cpm03.txt)
: >"$log"

bin=$(ensure_release) || fail "release build failed"

img=$REPO_DIR/fixtures/cpm03.img
rm -f "$img"
"$bin" mkdisk "$img" >>"$log" 2>&1 || fail "mkdisk exited nonzero"
size=$(stat -c %s "$img" 2>/dev/null || echo missing)
[ "$size" = 256256 ] || fail "image is '$size' bytes, want 256256"

before=$(cksum <"$img")
err=$("$bin" mkdisk "$img" 2>&1)
rc=$?
printf '%s\n' "$err" >>"$log"
[ "$rc" -eq 1 ] || fail "rerun without --force exited $rc, want 1"
[ -n "$err" ] || fail "rerun gave no error message"
[ "$(printf '%s\n' "$err" | wc -l)" -eq 1 ] || fail "rerun error is not one line"
printf '%s' "$err" | grep -qi panic && fail "rerun error mentions panic"
after=$(cksum <"$img")
[ "$before" = "$after" ] || fail "rerun overwrote the existing image"

# --force must overwrite: same path, expect success and a fresh image.
"$bin" mkdisk --force "$img" >>"$log" 2>&1 || fail "mkdisk --force failed"
[ "$(stat -c %s "$img")" = 256256 ] || fail "--force image wrong size"
pass