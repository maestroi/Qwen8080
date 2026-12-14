#!/bin/sh
# M9: done (ACCEPTANCE.md M9 / GOAL "Done means"): CI on push/PR builds,
# tests, runs clippy and fmt, downloads the four CPU test programs and boots a
# fresh image headless proving the M4-M7 outcomes; a v* tag publishes the
# linux x86_64 release with the CHANGELOG section as notes and the tag matches
# the Cargo.toml version; README gains a CP/M section. Red until M9 closes.
# Evidence: .git/openloop-evidence/cpm09.txt.
set -u
. "$(dirname "$0")/lib.sh"
MILE=cpm09
log=$(evidence_file cpm09.txt)
: >"$log"

ci=$REPO_DIR/.github/workflows/ci.yml
rel=$REPO_DIR/.github/workflows/release.yml
[ -f "$ci" ] || fail "no .github/workflows/ci.yml"
[ -f "$rel" ] || fail "no .github/workflows/release.yml"
grep -q 'TST8080' "$ci" || fail "ci.yml does not download/run TST8080"
for t in 8080EXM CPUTEST 8080PRE; do grep -q "$t" "$ci" || fail "ci.yml does not run $t"; done
grep -Eq 'mkdisk|boot' "$ci" || fail "ci.yml does not boot a fresh image headless"
grep -Eq 'fmt|clippy' "$ci" || fail "ci.yml does not run fmt/clippy"

# Versioning is one voice: Cargo.toml == CHANGELOG section == tag.
ver=$(sed -n 's/^version = "\([^"]*\)".*/\1/p' "$REPO_DIR/Cargo.toml" | head -n 1)
[ -n "$ver" ] || fail "no version in Cargo.toml"
grep -Eq "^##+ *\[?$ver" "$REPO_DIR/CHANGELOG.md" || fail "CHANGELOG has no section for $ver"
git -C "$REPO_DIR" rev-parse -q --verify "refs/tags/v$ver" >/dev/null 2>&1 \
	|| fail "no tag v$ver"
grep -Eq 'linux|x86_64' "$rel" || fail "release.yml does not build the linux x86_64 binary"

# README's CP/M section: make a disk, boot, the key map, file transfer.
grep -Eqi 'mkdisk' "$REPO_DIR/README.md" || fail "README has no mkdisk (make a disk)"
grep -Eqi 'boot .*cpm\.img|boot cpm' "$REPO_DIR/README.md" || fail "README has no boot instructions"
grep -Eqi 'Ctrl-C|ctrl-c' "$REPO_DIR/README.md" || fail "README key map has no Ctrl-C"
grep -Eqi 'Backspace' "$REPO_DIR/README.md" || fail "README key map has no Backspace"
grep -Eqi 'Ctrl-\]|ctrl-\]' "$REPO_DIR/README.md" || fail "README key map has no Ctrl-]"
grep -Eqi 'disk (put|get)|disk put' "$REPO_DIR/README.md" || fail "README has no file transfer"

# The repo builds from a fresh clone (no untracked dependencies).
fresh=/tmp/opencode/cpm09-fresh
rm -rf "$fresh"
git clone -q "$REPO_DIR" "$fresh" >>"$log" 2>&1 || fail "git clone failed"
( cd "$fresh" && ./verify.sh ) >>"$log" 2>&1 || fail "fresh clone verify.sh failed"

# Headless proof of the M4 outcome on a fresh image: sign-on, A>, TST8080.
bin=$(ensure_release) || fail "release build failed"
tst=$(fetch_fixture TST8080.COM https://altairclone.com/downloads/cpu_tests/TST8080.COM) \
	|| fail "fetch TST8080.COM"
img=$REPO_DIR/fixtures/cpm09.img
rm -f "$img"
"$bin" mkdisk "$img" >>"$log" 2>&1 || fail "mkdisk failed"
"$bin" disk put "$img" "$tst" >>"$log" 2>&1 || fail "disk put failed"
keys=$REPO_DIR/fixtures/cpm09-keys.txt
printf '100 TST8080\n100 \n' >"$keys"
out=$(timeout 300 "$bin" boot --headless --keys "$keys" --until 'A>' "$img" 2>>"$log")
rc=$?
printf '%s\n' "$out" >>"$log"
[ "$rc" -eq 0 ] || fail "headless run exited $rc"
printf '%s\n' "$out" | grep -q '64K CP/M 2.2' || fail "no sign-on"
printf '%s\n' "$out" | grep -q 'CPU IS OPERATIONAL' || fail "TST8080 did not pass from the prompt"
pass