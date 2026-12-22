#!/bin/sh
# M13: done state — CI workflow (build/tests/clippy/fmt + runs the four test
# programs), release workflow (v* tag -> linux x86_64 -> GitHub Releases with
# the CHANGELOG section), README covering install/CPU tests/assembly/play/
# keys, and the release proven locally (ACCEPTANCE.md M13): CHANGELOG.md
# carries the Cargo.toml version's section, release.yml parses, and a local
# release build prints that version via --version. The tag pin is retired
# here: a pushed tag exists only after a person merges (OpenLoop tags the
# merge), so no session check asks for one — CHECKS.md release-local-proof.
# Evidence: .git/openloop-evidence/m13.txt.
set -u
. "$(dirname "$0")/lib.sh"
MILE=m13
log=$(evidence_file m13.txt)
: >"$log"
ci=$REPO_DIR/.github/workflows/ci.yml
rel=$REPO_DIR/.github/workflows/release.yml
readme=$REPO_DIR/README.md
chlog=$REPO_DIR/CHANGELOG.md
[ -f "$ci" ] || fail "missing .github/workflows/ci.yml"
[ -f "$rel" ] || fail "missing .github/workflows/release.yml"
[ -f "$readme" ] || fail "missing README.md"
[ -f "$chlog" ] || fail "missing CHANGELOG.md"
for pat in clippy fmt test build TST8080; do
	grep -qi -- "$pat" "$ci" || { echo "ci.yml lacks '$pat'" >>"$log"; fail "ci.yml does not cover '$pat'"; }
done
for pat in 'v\*' release x86_64 CHANGELOG; do
	grep -q -- "$pat" "$rel" || { echo "release.yml lacks '$pat'" >>"$log"; fail "release.yml does not cover '$pat'"; }
done
grep -qiE 'cargo install|Releases' "$readme" || fail "README lacks install instructions"
grep -qiE 'cpm|TST8080' "$readme" || fail "README lacks how to run the CPU tests"
grep -qiE '\basm\b' "$readme" || fail "README lacks how to assemble"
grep -qiE '\bplay\b' "$readme" || fail "README lacks how to play"
grep -qiE 'coin|Esc|Space fire' "$readme" || fail "README lacks the key map"
ver=$(sed -n 's/^version[[:space:]]*=[[:space:]]*"\([0-9][^\"]*\)".*/\1/p' "$REPO_DIR/Cargo.toml" | head -1)
[ -n "$ver" ] || fail "no version in Cargo.toml"
echo "Cargo.toml version: $ver" >>"$log"
grep -q "^## \[$ver\]" "$chlog" || { echo "CHANGELOG.md has no section for $ver" >>"$log"; fail "CHANGELOG.md has no section for $ver"; }
echo "CHANGELOG.md section: ## [$ver]" >>"$log"
( cd "$REPO_DIR" && python3 -c "import yaml; yaml.safe_load(open('.github/workflows/release.yml'))" ) \
	|| { echo "release.yml does not parse" >>"$log"; fail "release.yml does not parse"; }
echo "release.yml parses" >>"$log"
( cd "$REPO_DIR" && cargo build -q --release -p i8080-cli ) \
	|| { echo "release build failed" >>"$log"; fail "release build failed"; }
"$REPO_DIR/target/release/i8080" --version | grep -q "$ver" \
	|| { echo "--version does not print $ver" >>"$log"; fail "--version does not print $ver"; }
echo "--version prints $ver" >>"$log"
pass
