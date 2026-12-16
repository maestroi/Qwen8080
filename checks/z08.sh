#!/bin/sh
# z08 — ACCEPTANCE M8 (GOAL "Done means"): the done state.
# - .github/workflows/ci.yml on push/PR runs fmt, clippy, build, test,
#   downloads ZEXDOC.COM and ZEXALL.COM from their source URLs and runs
#   outcomes 1-5 headless on --cpu z80;
# - .github/workflows/release.yml on a v* tag builds the linux x86_64 binary
#   and publishes a GitHub Release with the matching CHANGELOG section;
# - README gains a Z80 section (--cpu z80 + where to download
#   ZEXDOC/ZEXALL — the URLs, not the files);
# - the version has moved to the next minor (0.4.0 — re-pinned from 0.3.0
#   when the active goal's Done means moved the version on again; the
#   tag-match rule is enforced by release.yml itself at tag time).
# Red until M14 closes (the 8080-era workflows exist but know nothing of
# ZEXDOC/ZEXALL/--cpu z80, and the README/version have not moved).
# Evidence: .git/openloop-evidence/z08.txt.
set -u
. "$(dirname "$0")/lib.sh"
MILE=z08
log=$(evidence_file z08.txt)
: >"$log"

ci=$REPO_DIR/.github/workflows/ci.yml
rel=$REPO_DIR/.github/workflows/release.yml

[ -f "$ci" ] || fail "no .github/workflows/ci.yml"
[ -f "$rel" ] || fail "no .github/workflows/release.yml"

# CI: fmt, clippy, build, test (directly or via ./verify.sh), the Z80
# exerciser downloads, and the headless outcomes on --cpu z80.
for want in fmt clippy test; do
	grep -q "$want" "$ci" || fail "ci.yml does not run $want"
done
grep -qi 'zexdoc\.com' "$ci" || fail "ci.yml does not download ZEXDOC.COM"
grep -qi 'zexall\.com' "$ci" || fail "ci.yml does not download ZEXALL.COM"
grep -q -- '--cpu z80' "$ci" || fail "ci.yml does not run outcomes on --cpu z80"
grep -q 'headless' "$ci" || fail "ci.yml does not run the outcomes headless"

# Release: v* tag, linux x86_64 binary, GitHub Release, CHANGELOG notes.
grep -Eq 'v\*' "$rel" || fail "release.yml is not on v* tags"
grep -q 'release' "$rel" || fail "release.yml does not publish a release"
grep -qi 'changelog' "$rel" || fail "release.yml does not use CHANGELOG notes"

# README: a Z80 section naming --cpu z80 and the download URLs.
readme=$REPO_DIR/README.md
grep -q -- '--cpu z80' "$readme" || fail "README has no Z80 section (--cpu z80)"
grep -qi 'zexdoc\.com' "$readme" || fail "README does not name the ZEXDOC download URL"
grep -qi 'zexall\.com' "$readme" || fail "README does not name the ZEXALL download URL"

# Version moved to the next minor.
ver=$(sed -n 's/^[[:space:]]*version[[:space:]]*=[[:space:]]*"\([^"]*\)".*/\1/p' \
	"$REPO_DIR/Cargo.toml" | head -1)
printf 'Cargo.toml version: %s\n' "$ver" >>"$log"
[ "$ver" = 0.4.0 ] || fail "version is $ver, done state requires 0.4.0"
pass
