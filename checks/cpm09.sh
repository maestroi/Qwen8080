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
# The comment-mention class, closed across the WHOLE ci.yml and release.yml
# blocks in ONE rework (the fmt/clippy, cpmtools, HI-TECH and C-HELLO
# clause-by-clause precedents finished): every content grep runs on the
# comment-stripped body, passed as the second argument — a workflow naming
# a clause word only in a comment names that defect. Strictly stronger
# everywhere (the stripped body is a subset of the file); every defect is
# still named in the same run, no clause weakened.
has() { printf '%s\n' "$2" | grep -Eq -e "$1"; }
hasi() { printf '%s\n' "$2" | grep -Eqi -e "$1"; }

ci=$REPO_DIR/.github/workflows/ci.yml
rel=$REPO_DIR/.github/workflows/release.yml
[ -f "$ci" ] || note "no .github/workflows/ci.yml"
[ -f "$rel" ] || note "no .github/workflows/release.yml"
if [ -f "$ci" ]; then
	ci_body=$(grep -Ev '^[[:space:]]*#' "$ci")
	has 'TST8080' "$ci_body" || note "ci.yml does not download/run TST8080"
	for t in 8080EXM CPUTEST 8080PRE; do
		has "$t" "$ci_body" || note "ci.yml does not run $t"
	done
	# GOAL Done means bullet 1: "... and runs outcomes 1-5 headless" —
	# outcome 1 names "ZEXDOC and ZEXALL under `--cpu z80`": require
	# `--cpu z80` and `--headless` within 8 lines after a mention of the
	# program ON THE STRIPPED BODY (a window anchored on a comment line
	# passed before). No mention at all fails the same way, so this
	# strictly subsumes the bare word grep. The real ci.yml's z80-
	# exercisers job names both programs in its outcome-4 step, whose
	# `boot --cpu z80 --headless` run sits inside the window.
	for z in ZEXDOC ZEXALL; do
		printf '%s\n' "$ci_body" | grep -A8 -E "$z" | grep -q -- '--cpu z80' \
			|| note "ci.yml does not run $z under --cpu z80"
		printf '%s\n' "$ci_body" | grep -A8 -E "$z" | grep -q -- '--headless' \
			|| note "ci.yml does not run $z headless under --cpu z80"
	done
	# GOAL Done means bullet 1: "runs outcomes 1-5 headless" — the fresh-
	# image MAKE half (outcome 4's `i8080 mkdisk --hd work.img`, outcome
	# 1's 8" disk), split one grep per half (the cargo build|--release
	# precedent): the disjunctive `mkdisk|boot` grep was satisfied by the
	# boot alone. The boot half stays on the `boot.*--headless` grep below.
	has 'mkdisk' "$ci_body" \
		|| note "ci.yml does not make a fresh image (mkdisk)"
	# GOAL Done means bullet 1: "runs outcomes 1-5 headless" — the fresh-
	# image boot must itself run headless, on the stripped body.
	has 'boot.*--headless' "$ci_body" \
		|| note "ci.yml does not run the fresh-image boot headless"
	# GOAL Done means bullet 1: "runs outcomes 1-5 headless" — the two
	# make/boot halves GOAL names per outcome: outcome 4's `i8080 mkdisk
	# --hd work.img` (the bare `mkdisk` grep never pinned the --hd half — a
	# ci.yml making only the 8" image passed) and outcome 1's "the 8" CP/M
	# disk" boot run headless (the `boot.*--headless` grep is satisfied by
	# the z80 HD form alone; the 8" form is `boot --headless`, the z80 form
	# carries `--cpu z80` between the words). One grep per half on the
	# stripped body, strictly stronger (the cargo build|--release split
	# precedent).
	has 'mkdisk[[:space:]]+--hd' "$ci_body" \
		|| note "ci.yml does not make the 4 MB hard disk (mkdisk --hd) (GOAL outcome 4)"
	has 'boot --headless' "$ci_body" \
		|| note "ci.yml does not run the 8-inch disk headless (boot --headless) (GOAL outcome 1)"
	# GOAL Done means bullet 1: "build, tests, clippy, fmt" — one grep per
	# tool on the stripped body (the fmt/clippy split precedent).
	has 'clippy' "$ci_body" || note "ci.yml does not run clippy"
	has 'fmt' "$ci_body" || note "ci.yml does not run fmt"
	# GOAL Done means bullet 1: "CI on push and pull request: build, tests"
	# — trigger, build+tests and tests greps, on the stripped body.
	has '^[[:space:]]*push:' "$ci_body" || note "ci.yml does not run on push"
	has '^[[:space:]]*pull_request:' "$ci_body" || note "ci.yml does not run on pull request"
	has 'verify\.sh|cargo (build|test)' "$ci_body" || note "ci.yml does not build and run tests"
	has 'cargo test|verify\.sh' "$ci_body" || note "ci.yml does not run tests"
	# GOAL Done means bullet 1: "it installs cpmtools, downloads the HI-TECH
	# C files from their source URL" — install context, name and URL, on
	# the stripped body (the cpmtools/HI-TECH comment-mention precedents).
	hasi '(apt|install)[^#]*cpmtools|cpmtools[^#]*install' "$ci_body" \
		|| note "ci.yml does not install cpmtools"
	# GOAL Done means bullet 1: "it installs cpmtools ... and runs outcomes
	# 1-5 headless" — outcome 4's independent reader is `cpmls -f
	# z80pack-hd work.img` listing the same files as `i8080 disk ls` (GOAL
	# outcome 4). The install clause pins the install act, never that
	# cpmtools is USED: a workflow that installs it and never invokes it
	# passed every clause until now. One grep per half (the tool act and
	# the 4 MB diskdef), same stripped body, strictly stronger.
	has 'cpmls' "$ci_body" \
		|| note "ci.yml does not use cpmtools (cpmls) for the outcome-4 disk parity"
	has 'z80pack-hd' "$ci_body" \
		|| note "ci.yml does not list the 4 MB image with cpmls (z80pack-hd)"
	# GOAL Done means bullet 1: "runs outcomes 1-5 headless" with outcome 4
	# naming "`cpmls -f z80pack-hd work.img` ... lists the SAME FILES AS
	# `i8080 disk ls work.img`" — the cpmls/z80pack-hd clauses pinned the
	# reader's invocation, never that its listing is compared with disk ls
	# (a ci.yml running both listings without comparing passed). Window
	# anchored on the cpmls line (the ZEXDOC window precedent), comparison
	# act `diff`, stripped body — strictly stronger.
	printf '%s\n' "$ci_body" | grep -A8 -E 'cpmls' | grep -q 'diff' \
		|| note "ci.yml does not prove cpmls lists the same files as disk ls (GOAL outcome 4)"
	hasi 'hi-tech' "$ci_body" || note "ci.yml does not download the HI-TECH C files"
	hasi 'https?://[^[:space:]]*hi-tech' "$ci_body" \
		|| note "ci.yml does not download the HI-TECH C files from their source URL"
	# GOAL Done means bullet 1: "... downloads the HI-TECH C files from
	# their source URL" — the download ACT at the source URL: the name and
	# URL greps above pinned the words, never that the files are fetched
	# (a ci.yml echoing the URL passed — the CI_CPMTOOLS_NO_USE mirror,
	# pin the act not the word). Window anchored on the source-URL line
	# (the ZEXDOC window precedent), download act curl/wget, stripped body.
	printf '%s\n' "$ci_body" | grep -B8 -A8 -Ei 'https?://[^[:space:]]*hi-tech' \
		| grep -Eq 'curl|wget' \
		|| note "ci.yml does not download the HI-TECH C files (no download act at the source URL)"
	# GOAL Done means bullet 1: "... and runs outcomes 1-5 headless" —
	# the outcome runs, one grep per half (outcomes / BBC BASIC / hard
	# disk + HI-TECH) plus the outcome-5 compile act, on the stripped
	# body (the CI_Z80_ONLY / CI_CPMTOOLS_COMMENT / CI_HITECH_COMMENT /
	# CI_HITECH_NO_RUN clause precedents).
	has 'basic --headless|--cpu z80 --headless' "$ci_body" \
		|| note "ci.yml does not run the GOAL outcomes headless"
	has '--cpu z80 --headless' "$ci_body" \
		|| note "ci.yml does not run the hard disk and HI-TECH C outcomes headless under --cpu z80"
	has 'basic --headless' "$ci_body" \
		|| note "ci.yml does not run the BBC BASIC outcome headless"
	has 'C HELLO\.C' "$ci_body" \
		|| note "ci.yml does not run the HI-TECH C outcome headless"
	# GOAL Done means bullet 1: "runs outcomes 1-5 headless" — outcome 3 is
	# the saved BASIC program surviving a restart: SAVE "SQUARES" and LOAD
	# "SQUARES" on the image with `disk ls` listing SQUARES.BBC (GOAL
	# outcome 3). The outcome greps above pinned outcomes 1, 2, 4 and 5,
	# never outcome 3 — a ci.yml that saves nothing passed every clause. One
	# grep per half, same stripped body, strictly stronger.
	has 'SAVE' "$ci_body" \
		|| note "ci.yml does not run the GOAL outcome-3 SAVE persistence"
	has 'LOAD' "$ci_body" \
		|| note "ci.yml does not run the GOAL outcome-3 LOAD persistence"
	has 'SQUARES' "$ci_body" \
		|| note "ci.yml does not prove the saved program survives (SQUARES.BBC)"
	has 'disk ls' "$ci_body" \
		|| note "ci.yml does not list the saved program with disk ls (outcome-3 parity)"
	# GOAL Done means bullet 1: "runs outcomes 1-5 headless" — the last
	# three outcome halves: outcome 1 names "the assembler" (the real
	# ci.yml's cpm-boot job runs `ASM HELLO`), outcome 4 names "`DIR` at
	# `A>` lists the Digital Research tools, and `STAT` reports about 4 MB
	# of space", and outcome 5 closes "The same HELLO.COM run by the 8080
	# ... prints This CP/M program requires a Z80 CPU. instead". One grep
	# per half on the stripped body, strictly stronger.
	has 'ASM' "$ci_body" \
		|| note "ci.yml does not run the assembler (GOAL outcome 1)"
	has 'DIR' "$ci_body" \
		|| note "ci.yml does not run DIR at A> (GOAL outcome 4)"
	has 'STAT' "$ci_body" \
		|| note "ci.yml does not run STAT for the ~4 MB space (GOAL outcome 4)"
	has 'This CP/M program requires a Z80 CPU\.' "$ci_body" \
		|| note "ci.yml does not run the 8080 half of GOAL outcome 5 (This CP/M program requires a Z80 CPU.)"
	# GOAL Done means bullet 1: "runs outcomes 1-5 headless" with outcome 5
	# naming "HELLO.C ... is put on the hard disk with the compiler files" —
	# the compile/output greps pinned the compile act and the `hello, world`
	# output, never the put act (a ci.yml echoing both passed — the
	# CI_HITECH_NO_DOWNLOAD mirror, pin the act not the word). Window
	# anchored on a HELLO.C mention (the real ci.yml's printf line, the put
	# one line below it), put act `disk put`, stripped body.
	printf '%s\n' "$ci_body" | grep -A8 -E 'HELLO\.C' | grep -q 'disk put' \
		|| note "ci.yml does not put HELLO.C on the hard disk (GOAL outcome 5)"
	# GOAL Done means bullet 1: outcome 5 closes "The same HELLO.COM run by
	# the 8080 (`i8080 cpm HELLO.COM`) prints This CP/M program requires a
	# Z80 CPU. instead" — the refusal clause above pinned the printed
	# string, never the run act (pin the act not the word). The run precedes
	# the refusal check (the real ci.yml's `i8080 cpm fixtures/HELLO8080.COM`
	# line sits one line above the grep), so the window looks BEFORE the
	# refusal string; stripped body.
	printf '%s\n' "$ci_body" | grep -B8 -E 'This CP/M program requires a Z80 CPU\.' \
		| grep -Eq 'i8080 cpm' \
		|| note "ci.yml does not run HELLO.COM by the 8080 (i8080 cpm) (GOAL outcome 5)"
	# GOAL Done means bullet 1: "runs outcomes 1-5 headless" — the outcome
	# CONTENT halves: outcome 2 names the sign-on (`BBC BASIC (Z80) Version
	# 5.00`, `(C) Copyright R.T.Russell 2025`), the typed FOR/PRINT/NEXT/
	# RUN/LIST program and the `*BYE` exit; outcome 4 names "`DIR` ... lists
	# the Digital Research tools" and "`STAT` reports about 4 MB of space";
	# outcome 5 names the compiler sign-on (`Hi-Tech C Compiler (CP/M-80)
	# V3.09-…`, `Copyright (C) 1984-87 HI-TECH SOFTWARE`) and "`HELLO`
	# prints `hello, world`". One grep per half on the stripped body,
	# strictly stronger (the real ci.yml carries every one).
	has 'Version 5\.00' "$ci_body" \
		|| note "ci.yml does not prove the BBC BASIC sign-on (Version 5.00) (GOAL outcome 2)"
	has 'R\.T\.Russell' "$ci_body" \
		|| note "ci.yml does not prove the BBC BASIC copyright (R.T.Russell) (GOAL outcome 2)"
	has 'FOR I=1 TO' "$ci_body" \
		|| note "ci.yml does not run the outcome-2 program (FOR/PRINT/NEXT) (GOAL outcome 2)"
	has 'RUN' "$ci_body" \
		|| note "ci.yml does not run the outcome-2 program (RUN) (GOAL outcome 2)"
	has 'LIST' "$ci_body" \
		|| note "ci.yml does not show the outcome-2 program with LIST (GOAL outcome 2)"
	has '\*BYE' "$ci_body" \
		|| note "ci.yml does not run the outcome-2 *BYE exit (GOAL outcome 2)"
	# GOAL outcome 2 closes "... and `Ctrl-]` quits from anywhere" (Done
	# means bullet 1: "runs outcomes 1-5 headless" with outcome 6's headless
	# form proving outcomes 2-5) — the sign-on/program/*BYE greps pinned the
	# other halves, never the Ctrl-] quit (a ci.yml exiting only via *BYE
	# passed). One grep per half on the stripped body, strictly stronger;
	# the real ci.yml's outcome-4 step types `^]` in its keys.
	has '\^\]' "$ci_body" \
		|| note "ci.yml does not run the Ctrl-] quit (GOAL outcome 2)"
	has 'PIP' "$ci_body" \
		|| note "ci.yml does not prove DIR lists the Digital Research tools (PIP) (GOAL outcome 4)"
	has 'Space: 4' "$ci_body" \
		|| note "ci.yml does not prove STAT reports about 4 MB of space (GOAL outcome 4)"
	has 'Hi-Tech Z80 C Compiler' "$ci_body" \
		|| note "ci.yml does not prove the HI-TECH C compiler sign-on (GOAL outcome 5)"
	has 'HI-TECH SOFTWARE' "$ci_body" \
		|| note "ci.yml does not prove the HI-TECH SOFTWARE copyright (GOAL outcome 5)"
	has 'hello, world' "$ci_body" \
		|| note "ci.yml does not prove HELLO prints hello, world (GOAL outcome 5)"
	# GOAL Done means bullet 1: "runs outcomes 1-5 headless" — outcome 2
	# names the typed program `20 PRINT I*I`, `30 NEXT` and "RUN prints
	# three lines ending in 1, 4 and 9"; the gate's FOR/RUN/LIST/*BYE
	# greps pinned the other halves only (the FOR clause's own message
	# claimed FOR/PRINT/NEXT while pinning FOR alone — the message's
	# over-promise was never the clause). One grep per half on the
	# stripped body, strictly stronger; the real ci.yml carries all three
	# on its outcome-2/3 run lines (`20 PRINT I*I`, `30 NEXT` in the keys
	# printf; `for v in 1 4 9` in the output check).
	has 'PRINT I\*I' "$ci_body" \
		|| note "ci.yml does not run the outcome-2 program (PRINT I*I) (GOAL outcome 2)"
	has '30 NEXT' "$ci_body" \
		|| note "ci.yml does not run the outcome-2 program (30 NEXT) (GOAL outcome 2)"
	has '1 4 9' "$ci_body" \
		|| note "ci.yml does not prove RUN prints three lines ending in 1, 4 and 9 (GOAL outcome 2)"
	# GOAL Done means bullet 1 with outcome 6's named headless form:
	# `--headless --keys keys.txt` — the `basic --headless` and
	# `--cpu z80 --headless` greps pinned the flags, never the key-file
	# half of the form.
	has '--keys' "$ci_body" \
		|| note "ci.yml does not run the headless outcomes with the key file (--keys) (GOAL outcome 6)"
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
	# The release block's greps ran on the raw file — a comment naming the
	# publish act, the linux/x86_64 targets, the build, the notes source,
	# the section extraction, the tag comparison or the tags entry passed
	# them. Same whole-block comment-stripping rework as the ci.yml block
	# above, in ONE rework for every clause — strictly stronger, same
	# named defects, every one still named in one run.
	rel_body=$(grep -Ev '^[[:space:]]*#' "$rel")
	hasi 'release create|action-gh-release|create-release' "$rel_body" \
		|| note "release.yml does not publish a GitHub Release"
	# GOAL Done means bullet 2: "builds the linux x86_64 binary" — one
	# grep per word (the fmt/clippy split precedent) plus the build act,
	# on the stripped body.
	has 'linux' "$rel_body" || note "release.yml does not build the linux x86_64 binary"
	has 'x86_64' "$rel_body" || note "release.yml does not build the x86_64 binary"
	# GOAL Done means bullet 2: "builds the linux x86_64 binary" — the
	# release publishes the RELEASE binary, so the disjunctive grep split
	# one per half (the fmt/clippy and linux/x86_64 precedents): a
	# debug-only `cargo build` or a `--release` mention without the build
	# act each name their half in one run. Strictly stronger (both greps
	# green implies the old disjunction green).
	has 'cargo build' "$rel_body" \
		|| note "release.yml does not build the binary"
	has '--release' "$rel_body" \
		|| note "release.yml does not build the release binary"
	# GOAL Done means bullet 2: "... publishes a GitHub Release with the
	# CHANGELOG SECTION as notes" — the word, the file read, the notes
	# file and the section extraction, on the stripped body (the
	# REL_CHANGELOG_MENTION / REL_ALL_CHANGELOG precedents).
	hasi 'changelog' "$rel_body" || note "release.yml does not use the CHANGELOG section as notes"
	has 'CHANGELOG\.md' "$rel_body" \
		|| note "release.yml does not read CHANGELOG.md for the notes"
	has 'notes-file|body_path' "$rel_body" \
		|| note "release.yml does not publish the notes from a file"
	has '## \[' "$rel_body" \
		|| note "release.yml does not extract the CHANGELOG section for the version"
	# GOAL Done means bullet 2: "... the tag matches the Cargo.toml
	# version" — the workflow READS the manifest version (the Cargo.toml
	# window), references the pushed tag (GITHUB_REF / github.ref) and
	# COMPARES the two (a shell comparison in the window), all on the
	# stripped body — strictly stronger than each raw-file clause.
	printf '%s\n' "$rel_body" | grep -A8 -E 'Cargo\.toml' | grep -Eq 'version' \
		|| note "release.yml does not check the tag matches the Cargo.toml version"
	has 'GITHUB_REF|github\.ref' "$rel_body" \
		|| note "release.yml does not check the tag matches the Cargo.toml version"
	printf '%s\n' "$rel_body" | grep -A8 -E 'Cargo\.toml' | grep -Eq '\[.*[!=]=.*\]' \
		|| note "release.yml does not check the tag matches the Cargo.toml version"
	# GOAL Done means bullet 2: "pushing a `v*` tag builds ..." — the
	# `tags:` trigger list and its own `v*` entry (the
	# REL_TAGS_NO_V_MENTIONED precedent), on the stripped body.
	has 'tags:' "$rel_body" \
		&& has "^[[:space:]]*-[[:space:]]*[\"']?v\*[\"']?[[:space:]]*$" "$rel_body" \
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
