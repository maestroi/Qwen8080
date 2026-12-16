#!/bin/sh
# M9: done (ACCEPTANCE.md M9 / GOAL "Done means"): CI on push/PR builds,
# tests, runs clippy and fmt, downloads the four CPU test programs and boots a
# fresh image headless proving the M4-M7 outcomes; a v* tag publishes the
# linux x86_64 release with the CHANGELOG section as notes and the tag matches
# the Cargo.toml version; README gains a CP/M section. Red until M9 closes.
# Every clause runs and every defect is named in one run: the old fail-fast
# exit hid everything after the first red clause, so in the tag-pin red state
# (`no tag v0.4.0`) the clauses after it never ran and "fix only the defects
# it names" needed hand extraction. Each clause still gates PASS unchanged.
# Probe hook: Z_REPO (lib.sh) redirects the gate at a fixture repo — the
# defect-naming regression test checks/test_cpm09.py uses it.
# Evidence: .git/openloop-evidence/cpm09.txt.
set -u
. "$(dirname "$0")/lib.sh"
MILE=cpm09
log=$(evidence_file cpm09.txt)
: >"$log"

FAILS=0
note() { printf '%s: FAIL: %s\n' "$MILE" "$1"; FAILS=$((FAILS + 1)); }

ci=$REPO_DIR/.github/workflows/ci.yml
rel=$REPO_DIR/.github/workflows/release.yml
[ -f "$ci" ] || note "no .github/workflows/ci.yml"
[ -f "$rel" ] || note "no .github/workflows/release.yml"
if [ -f "$ci" ]; then
	grep -q 'TST8080' "$ci" || note "ci.yml does not download/run TST8080"
	for t in 8080EXM CPUTEST 8080PRE; do grep -q "$t" "$ci" || note "ci.yml does not run $t"; done
	# GOAL Done means bullet 1: "... and runs outcomes 1-5 headless" —
	# outcome 1 names "ZEXDOC and ZEXALL under `--cpu z80`"; the bare
	# word greps never pinned the `--cpu z80` half (a ci.yml running the
	# exercisers on any CPU passed, though this very message says "under
	# --cpu z80"). Require `--cpu z80` within 8 lines after a mention of
	# the program (the match line included) — no mention at all fails the
	# same way, so this strictly subsumes the bare word grep. The real
	# ci.yml's z80-exercisers job names both programs in its outcome-4
	# step, whose `boot --cpu z80 --headless` run sits inside the window.
	for z in ZEXDOC ZEXALL; do
		grep -A8 -E "$z" "$ci" | grep -q -- '--cpu z80' \
			|| note "ci.yml does not run $z under --cpu z80"
		# GOAL Done means bullet 1: "runs outcomes 1-5 headless" —
		# outcome 1 names "ZEXDOC and ZEXALL under `--cpu z80`"; the
		# window clause above pinned the CPU half, never the headless
		# half (an interactive exerciser run passed). Same window,
		# same OR-over-mentions shape — strictly stronger.
		grep -A8 -E "$z" "$ci" | grep -q -- '--headless' \
			|| note "ci.yml does not run $z headless under --cpu z80"
	done
	grep -Eq 'mkdisk|boot' "$ci" || note "ci.yml does not boot a fresh image headless"
	# GOAL Done means bullet 1: "runs outcomes 1-5 headless" — the
	# mkdisk/boot grep above never pinned that the fresh-image boot
	# itself runs headless (an interactive `boot cpm.img` passed it);
	# outcome 1's prompt run must be headless like the BASIC/Z80
	# outcome runs below. Strictly stronger, same outcome family.
	grep -Eq 'boot.*--headless' "$ci" \
		|| note "ci.yml does not run the fresh-image boot headless"
	# GOAL Done means bullet 1: "build, tests, clippy, fmt" — the
	# disjunctive `fmt|clippy` grep never pinned each tool (a ci.yml
	# running only fmt passed while clippy was absent). One grep per tool,
	# same named-defect family — strictly stronger, nothing weakened.
	# The bare word greps also never pinned the run half (a ci.yml naming
	# clippy and fmt only in a comment passed them — the cpmtools
	# comment-mention precedent shape): strip comment lines, then grep —
	# strictly stronger (a non-comment mention passes both).
	grep -Ev '^[[:space:]]*#' "$ci" | grep -Eq 'clippy' \
		|| note "ci.yml does not run clippy"
	grep -Ev '^[[:space:]]*#' "$ci" | grep -Eq 'fmt' \
		|| note "ci.yml does not run fmt"
	# GOAL Done means bullet 1: "CI on push and pull request: build, tests,
	# clippy, fmt; it installs cpmtools, downloads the HI-TECH C files from
	# their source URL" — the trigger, build+tests, cpmtools and HI-TECH
	# halves had no clause (the fmt/clippy and program-name greps alone
	# never pinned them).
	grep -Eq '^[[:space:]]*push:' "$ci" || note "ci.yml does not run on push"
	grep -Eq '^[[:space:]]*pull_request:' "$ci" || note "ci.yml does not run on pull request"
	grep -Eq 'verify\.sh|cargo (build|test)' "$ci" || note "ci.yml does not build and run tests"
	# GOAL Done means bullet 1: "build, tests" — the disjunctive grep above
	# never pinned the tests half (a ci.yml running only `cargo build`
	# passed it). verify.sh runs the tests (LESSONS: fmt, build, clippy,
	# tests), so it counts for the tests half too.
	grep -Eq 'cargo test|verify\.sh' "$ci" || note "ci.yml does not run tests"
	# GOAL Done means bullet 1: "it installs cpmtools" — the bare
	# cpmtools word grep never pinned the install act (a ci.yml naming
	# cpmtools in a comment passed it). Require cpmtools in an install
	# context (apt/install ... cpmtools, or cpmtools ... install), same
	# named defect. The context grep itself matched a COMMENT line too
	# (`# TODO: sudo apt-get install -y cpmtools` passed it) — strip
	# comment lines first, then grep (the fmt/clippy comment-mention
	# precedent) — strictly stronger.
	grep -Ev '^[[:space:]]*#' "$ci" \
		| grep -Eqi '(apt|install)[^#]*cpmtools|cpmtools[^#]*install' \
		|| note "ci.yml does not install cpmtools"
	grep -Ev '^[[:space:]]*#' "$ci" | grep -Eqi 'hi-tech' \
		|| note "ci.yml does not download the HI-TECH C files"
	# GOAL Done means bullet 1: "... downloads the HI-TECH C files from
	# their source URL" — the bare hi-tech grep above never pinned the URL
	# (a ci.yml naming hi-tech without any source URL passed it). Both
	# greps comment-stripped (a comment-only mention passed both — the
	# fmt/clippy comment-mention precedent) — strictly stronger.
	grep -Ev '^[[:space:]]*#' "$ci" \
		| grep -Eqi 'https?://[^[:space:]]*hi-tech' \
		|| note "ci.yml does not download the HI-TECH C files from their source URL"
	# GOAL Done means bullet 1: "... and runs outcomes 1-5 headless" —
	# the mkdisk/boot grep above pins the fresh-image boot, not the Z80
	# outcome runs (BBC BASIC / hard disk / HI-TECH C headless).
	grep -Eq 'basic --headless|--cpu z80 --headless' "$ci" \
		|| note "ci.yml does not run the GOAL outcomes headless"
	# GOAL Done means bullet 1: "runs outcomes 1-5 headless" — outcomes
	# 4-5 (the hard disk, HI-TECH C) run under `boot --cpu z80 --headless`;
	# the disjunctive grep above never pinned that half (a ci.yml whose only
	# headless run is `basic --headless` passed it).
	grep -Eq -e '--cpu z80 --headless' "$ci" \
		|| note "ci.yml does not run the hard disk and HI-TECH C outcomes headless under --cpu z80"
	# GOAL Done means bullet 1: "runs outcomes 1-5 headless" — outcome 2
	# is the BBC BASIC headless run (`i8080 basic --headless`); the
	# disjunctive grep above is satisfied by the `--cpu z80 --headless`
	# branch alone (a ci.yml whose only headless run is the Z80 boot
	# passed it). One grep per half — strictly stronger (the fmt/clippy
	# split precedent).
	grep -Eq 'basic --headless' "$ci" \
		|| note "ci.yml does not run the BBC BASIC outcome headless"
	# GOAL Done means bullet 1: "... and runs outcomes 1-5 headless" —
	# outcome 5 is the HI-TECH C compile-and-run (`C HELLO.C`); the
	# download greps above pinned the download half, never the run
	# (a ci.yml downloading the files without running them passed).
	# Comment-stripped run-act grep (the fmt/clippy precedent) —
	# strictly stronger, same outcome family.
	grep -Ev '^[[:space:]]*#' "$ci" | grep -Eq 'C HELLO\.C' \
		|| note "ci.yml does not run the HI-TECH C outcome headless"
fi

# Versioning is one voice: Cargo.toml == CHANGELOG section == tag.
ver=$(sed -n 's/^version = "\([^"]*\)".*/\1/p' "$REPO_DIR/Cargo.toml" | head -n 1)
if [ -z "$ver" ]; then
	note "no version in Cargo.toml"
else
	grep -Eq "^##+ *\[?$ver" "$REPO_DIR/CHANGELOG.md" || note "CHANGELOG has no section for $ver"
	git -C "$REPO_DIR" rev-parse -q --verify "refs/tags/v$ver" >/dev/null 2>&1 \
		|| note "no tag v$ver"
	# GOAL Done means bullet 2: "the tag matches the Cargo.toml version,
	# which moves to the next minor version" — the one-voice clause never
	# pinned the bump (a re-release of an old version with a newer tag
	# already present passed it). Read-only: git tag -l never moves state.
	prior=$(git -C "$REPO_DIR" tag -l 'v*' | grep -vx "v$ver" | sort -V | tail -n 1)
	if [ -n "$prior" ]; then
		[ "$(printf '%s\n%s\n' "${prior#v}" "$ver" | sort -V | tail -n 1)" = "$ver" ] \
			|| note "version $ver does not move past the latest tag $prior"
		# GOAL Done means bullet 2: "... which moves to the next minor
		# version" — the past-latest check above never pinned *next*: a jump
		# 0.3.0 -> 0.5.0 with no 0.4.0 tag passed. Numeric minor compare via
		# awk (dash has no 10# radix syntax); read-only git tag state.
		awk -F. -v p="${prior#v}" -v v="$ver" \
			'BEGIN { split(p, pa, "."); split(v, va, "."); exit !(va[1] == pa[1] && va[2] == pa[2] + 1) }' \
			|| note "version $ver does not move to the next minor version from $prior"
	fi
fi
# GOAL Done means bullet 2: "pushing a `v*` tag builds the linux
# x86_64 binary AND PUBLISHES A GITHUB RELEASE ..." — the trigger and
# notes greps pin when it fires and what its notes are, never that a
# release is published at all (a build-and-extract workflow passed
# every clause until now).
if [ -f "$rel" ]; then
	grep -Eiq 'release create|action-gh-release|create-release' "$rel" \
		|| note "release.yml does not publish a GitHub Release"
	# GOAL Done means bullet 2: "builds the linux x86_64 binary" — the
	# disjunctive grep is subsumed by the x86_64 grep below it, so the
	# `linux` word was never independently pinned (an x86_64-only
	# workflow passed both). One grep per word, same named defect —
	# strictly stronger (the fmt/clippy split precedent).
	grep -Eq 'linux' "$rel" || note "release.yml does not build the linux x86_64 binary"
	# GOAL Done means bullet 2: "... builds the linux x86_64 binary" — the
	# disjunctive grep above never pinned the x86_64 half (a workflow
	# naming only `linux` passed it).
	grep -Eq 'x86_64' "$rel" || note "release.yml does not build the x86_64 binary"
	# GOAL Done means bullet 2: "... builds the linux x86_64 binary" — the
	# target greps above pin the name, never the build act (a workflow that
	# only publishes prebuilt artefacts passed them).
	grep -Eq 'cargo build|--release' "$rel" \
		|| note "release.yml does not build the binary"
	grep -Eiq 'changelog' "$rel" || note "release.yml does not use the CHANGELOG section as notes"
	# GOAL Done means bullet 2: "... publishes a GitHub Release with the
	# CHANGELOG section as notes" — the word grep above never pinned the
	# notes source (a workflow naming CHANGELOG in a step but publishing
	# stub notes passed it). The notes must come from the CHANGELOG.md
	# file, handed to the release as a notes file (gh --notes-file /
	# action-gh-release body_path).
	grep -Eq 'CHANGELOG\.md' "$rel" \
		|| note "release.yml does not read CHANGELOG.md for the notes"
	grep -Eq 'notes-file|body_path' "$rel" \
		|| note "release.yml does not publish the notes from a file"
	# GOAL Done means bullet 2: "... publishes a GitHub Release with the
	# CHANGELOG SECTION as notes" — the CHANGELOG.md-read and notes-file
	# greps above never pinned the section half (a workflow dumping the
	# whole CHANGELOG as notes passed them). Require the `## [` section
	# header the extraction keys on.
	grep -Eq '## \[' "$rel" \
		|| note "release.yml does not extract the CHANGELOG section for the version"
	# GOAL Done means bullet 2: "... the tag matches the Cargo.toml
	# version" — the one-voice clause pins the repo state at gate time,
	# never that the workflow enforces the match at push time (a
	# release.yml publishing any tag without checking passed). The bare
	# `Cargo.toml` word grep never pinned the version-read half either
	# (a comment mention passed); require `version` within 8 lines after
	# a Cargo.toml mention (the match line included) — the manifest
	# version read the check needs — strictly subsuming the bare grep.
	grep -A8 -E 'Cargo\.toml' "$rel" | grep -Eq 'version' \
		|| note "release.yml does not check the tag matches the Cargo.toml version"
	# GOAL Done means bullet 2: "... the tag matches the Cargo.toml
	# version" — the window clause above pins the workflow READS the
	# manifest version, never that it references the pushed tag at all
	# (a workflow reading the version against a hard-coded tag passed).
	# A tag-triggered workflow knows the tag only through GITHUB_REF /
	# github.ref — strictly stronger, same named defect.
	grep -Eq 'GITHUB_REF|github\.ref' "$rel" \
		|| note "release.yml does not check the tag matches the Cargo.toml version"
	# GOAL Done means bullet 2: "... the tag matches the Cargo.toml
	# version" — the two clauses above pinned that the workflow READS
	# the manifest version and references the tag, never that it
	# COMPARES the two (a workflow reading both against separate
	# purposes passed). Require a shell comparison within the
	# Cargo.toml window — strictly stronger, same named defect.
	grep -A8 -E 'Cargo\.toml' "$rel" | grep -Eq '\[.*[!=]=.*\]' \
		|| note "release.yml does not check the tag matches the Cargo.toml version"
	# GOAL Done means bullet 2: "pushing a `v*` tag builds ..." — the
	# trigger had no clause (the linux/x86_64 and changelog greps alone
	# never pinned it). The bare `tags:` grep never pinned the `v*` half
	# either (a `tags: - "*"` workflow fired every clause), and the
	# separate `v*` word grep never pinned WHERE it sits (a `tags: - "*"`
	# with `v*` only in a comment passed both). Require the `v*` pattern
	# as the tags trigger's own list entry — strictly stronger, same
	# named defect.
	grep -Eq 'tags:' "$rel" \
		&& grep -Eq "^[[:space:]]*-[[:space:]]*[\"']?v\*[\"']?[[:space:]]*$" "$rel" \
		|| note "release.yml does not trigger on a v* tag"
fi

# README's CP/M section: make a disk, boot, the key map, file transfer.
grep -Eqi 'mkdisk' "$REPO_DIR/README.md" || note "README has no mkdisk (make a disk)"
grep -Eqi 'boot .*cpm\.img|boot cpm' "$REPO_DIR/README.md" || note "README has no boot instructions"
grep -Eqi 'Ctrl-C|ctrl-c' "$REPO_DIR/README.md" || note "README key map has no Ctrl-C"
grep -Eqi 'Backspace' "$REPO_DIR/README.md" || note "README key map has no Backspace"
grep -Eqi 'Ctrl-\]|ctrl-\]' "$REPO_DIR/README.md" || note "README key map has no Ctrl-]"
grep -Eqi 'disk (put|get)|disk put' "$REPO_DIR/README.md" || note "README has no file transfer"

# GOAL Done means bullet 3: "README gains sections for `i8080 basic` (with
# BBC BASIC's licence and credit) and for the hard disk and HI-TECH C (where
# to download the compiler, not the files; a first program)" — the
# mkdisk/boot/keymap/file-transfer greps above pin the disk content, never
# these sections (a README without them passed every clause until now).
grep -Eqi '^#+.*basic' "$REPO_DIR/README.md" || note "README has no i8080 basic section"
# GOAL Done means bullet 3: "README gains sections for `i8080 basic` (with
# BBC BASIC's licence and credit)" — the bare licence/credit greps never
# pinned that the words sit INSIDE the basic section (a README with the
# licence in a footer passed). Section body = the heading's lines up to the
# next heading; strictly stronger (the body is a subset of the file), same
# named defects.
basic_body=$(awk 'tolower($0) ~ /^#+.*basic/ {f=1;next} /^#/ {f=0} f' "$REPO_DIR/README.md")
printf '%s\n' "$basic_body" | grep -Eqi 'licen[cs]e' || note "README has no BBC BASIC licence"
printf '%s\n' "$basic_body" | grep -Eqi 'credit' || note "README has no BBC BASIC credit"
grep -Eqi '^#+.*hard disk' "$REPO_DIR/README.md" || note "README has no hard disk section"
grep -Eqi 'hi-tech' "$REPO_DIR/README.md" || note "README has no HI-TECH C section"
# GOAL Done means bullet 3: "README gains sections for ... the hard disk
# and HI-TECH C" — the bare hi-tech grep above never pinned the section
# half the basic and hard-disk greps do (a README mentioning HI-TECH C in
# prose passed it).
grep -Eqi '^#+.*hi-tech' "$REPO_DIR/README.md" \
	|| note "README has no HI-TECH C section heading"
# GOAL Done means bullet 3: "sections for ... HI-TECH C (where to download
# the compiler, not the files; a first program)" — the bare URL/first-program
# greps never pinned that they sit INSIDE the HI-TECH C section. Same
# section-body shape as the basic section above — strictly stronger.
hi_tech_body=$(awk 'tolower($0) ~ /^#+.*hi-tech/ {f=1;next} /^#/ {f=0} f' "$REPO_DIR/README.md")
printf '%s\n' "$hi_tech_body" | grep -Eqi 'https?://[^ >[:space:]]*hi-tech' \
	|| note "README has no HI-TECH C download URL"
printf '%s\n' "$hi_tech_body" | grep -Eq 'HELLO' \
	|| note "README has no HI-TECH C first program"

# The repo builds from a fresh clone (no untracked dependencies).
fresh=/tmp/opencode/cpm09-fresh
rm -rf "$fresh"
if git clone -q "$REPO_DIR" "$fresh" >>"$log" 2>&1; then
	( cd "$fresh" && ./verify.sh ) >>"$log" 2>&1 || note "fresh clone verify.sh failed"
else
	note "git clone failed"
fi

# Headless proof of the M4 outcome on a fresh image: sign-on, A>, TST8080.
bin=$(ensure_release)
if [ -z "$bin" ]; then
	note "release build failed"
else
	tst=$(fetch_fixture TST8080.COM https://altairclone.com/downloads/cpu_tests/TST8080.COM)
	if [ -z "$tst" ]; then
		note "fetch TST8080.COM"
	else
		mkdir -p "$REPO_DIR/fixtures"
		img=$REPO_DIR/fixtures/cpm09.img
		rm -f "$img"
		"$bin" mkdisk "$img" >>"$log" 2>&1 || note "mkdisk failed"
		"$bin" disk put "$img" "$tst" >>"$log" 2>&1 || note "disk put failed"
		keys=$REPO_DIR/fixtures/cpm09-keys.txt
		printf '100 TST8080\n100 \n' >"$keys"
		out=$(timeout 300 "$bin" boot --headless --keys "$keys" --until 'A>' "$img" 2>>"$log")
		rc=$?
		printf '%s\n' "$out" >>"$log"
		[ "$rc" -eq 0 ] || note "headless run exited $rc"
		printf '%s\n' "$out" | grep -q '64K CP/M 2.2' || note "no sign-on"
		printf '%s\n' "$out" | grep -q 'CPU IS OPERATIONAL' || note "TST8080 did not pass from the prompt"
	fi
fi

if [ "$FAILS" -gt 0 ]; then
	exit 1
fi
pass
