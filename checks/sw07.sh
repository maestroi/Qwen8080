#!/bin/sh
# sw07 — ACCEPTANCE M7 / GOAL "Done means": the done state. CI on push and
# pull request runs build, tests, clippy and fmt (./verify.sh), installs
# cpmtools, downloads the HI-TECH C files from their source URL and runs
# GOAL outcomes 1–5 headless; a `v*` tag builds the linux x86_64 binary and
# publishes a GitHub Release with the CHANGELOG section as notes, the tag
# matching the Cargo.toml version, which moves to the next minor (0.5.0)
# with its CHANGELOG section; README gains an `i8080 basic` section (with
# BBC BASIC's licence and credit), a hard-disk section and a HI-TECH C
# section (where to download the compiler — the URLs, not the files; a
# first program). Green at M7 closure (2026-12-16) — ci.yml's z80-software
# job installs cpmtools, downloads the agn453 dist and runs the outcomes
# headless, the README has the three sections and the version moved to
# 0.5.0. Evidence:
# .git/openloop-evidence/sw07.txt.
set -u
. "$(dirname "$0")/lib.sh"
MILE=sw07
log=$(evidence_file sw07.txt)
: >"$log"

ci=$REPO_DIR/.github/workflows/ci.yml
rel=$REPO_DIR/.github/workflows/release.yml
readme=$REPO_DIR/README.md

[ -f "$ci" ] || fail "no .github/workflows/ci.yml"
[ -f "$rel" ] || fail "no .github/workflows/release.yml"
[ -f "$readme" ] || fail "no README.md"

# CI: push and PR, fmt/clippy/build/test, cpmtools, the HI-TECH download,
# and the GOAL outcomes headless.
grep -Eq 'pull_request' "$ci" || fail "ci.yml does not run on pull_request"
for want in fmt clippy test; do
	grep -q "$want" "$ci" || fail "ci.yml does not run $want"
done
grep -qi 'cpmtools' "$ci" || fail "ci.yml does not install cpmtools"
grep -q 'agn453' "$ci" || fail "ci.yml does not download the HI-TECH C files from their source URL"
grep -q -- '--headless' "$ci" || fail "ci.yml does not run the outcomes headless"
grep -q 'hello, world' "$ci" || fail "ci.yml does not prove outcome 5 (hello, world)"
grep -q 'BBC BASIC' "$ci" || fail "ci.yml does not prove outcome 2 (BBC BASIC)"

# Release: v* tag, linux x86_64, GitHub Release, CHANGELOG notes, and the
# tag == Cargo.toml version rule enforced in the workflow.
grep -Eq 'v\*' "$rel" || fail "release.yml is not on v* tags"
grep -q 'release' "$rel" || fail "release.yml does not publish a release"
grep -qi 'x86_64' "$rel" || fail "release.yml does not build the linux x86_64 binary"
grep -qi 'changelog' "$rel" || fail "release.yml does not use CHANGELOG notes"
grep -qi 'version' "$rel" || fail "release.yml does not enforce tag == Cargo.toml version"

# README: basic (with licence and credit), hard disk, HI-TECH C (URLs + a
# first program).
grep -qi 'i8080 basic' "$readme" || fail "README has no i8080 basic section"
grep -q 'BBC BASIC' "$readme" || fail "README's basic section does not credit BBC BASIC"
grep -Eiq 'R\.T\. ?Russell' "$readme" || fail "README does not credit R.T. Russell"
grep -Eiq 'licen[sc]e' "$readme" || fail "README does not name BBC BASIC's licence"
grep -q -- 'mkdisk --hd' "$readme" || fail "README has no hard-disk section (mkdisk --hd)"
grep -q 'HI-TECH' "$readme" || fail "README has no HI-TECH C section"
grep -q 'agn453' "$readme" || fail "README does not name the HI-TECH C download URL"
grep -q 'HELLO' "$readme" || fail "README has no first program (HELLO)"

# Version moved to the next minor with its CHANGELOG section.
ver=$(sed -n 's/^[[:space:]]*version[[:space:]]*=[[:space:]]*"\([^"]*\)".*/\1/p' \
	"$REPO_DIR/Cargo.toml" | head -1)
printf 'Cargo.toml version: %s (done state requires 0.5.0)\n' "$ver" >>"$log"
[ "$ver" = 0.5.0 ] || fail "version is $ver, done state requires 0.5.0"
grep -q '^## \[0.5.0\]' "$REPO_DIR/CHANGELOG.md" || fail "CHANGELOG has no [0.5.0] section"
pass