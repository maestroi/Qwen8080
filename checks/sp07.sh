#!/bin/sh
# sp07 — ZX Spectrum plan M7: the done state. The gate: (1) a missing or
# invalid file gives a one-line error and exit code 1, never a panic (missing
# .z80/.tap, a truncated snapshot, an unknown extension); (2) Ctrl-] quits
# from anywhere and leaves the terminal as it was (pty_drive); (3) README and
# TRY-IT cover the Spectrum; (4) CI green including the existing checks
# (ci.yml runs the Spectrum headless outcomes plus ./verify.sh); (5) the
# release binary builds and --help lists spectrum; (6) the release proven
# locally per the standing ruling (release.yml exists and parses, a local
# release build prints the manifest's own version — no push, the tag pin
# stays merge-side); (7) fetched taps/PNGs and run-made snapshots stay out of
# git (git status clean); (8) every pre-existing command still works
# (--help, sw01–sw07, cpm01–cpm08, the parked m/z batteries per CHECKS.md).
# Probe hook (lib.sh Z_REPO precedent): point Z_REPO at a fixture repo with
# no product to prove the gate can fail.
# Evidence: .git/openloop-evidence/sp07.txt.
set -u
. "$(dirname "$0")/lib.sh"
MILE=sp07
log=$(evidence_file sp07.txt)
: >"$log"

bin=$(ensure_release) || fail "release build failed (see $log)"

# 1. One-line errors, exit 1, never a panic.
mkdir -p /tmp/opencode
printf 'Z' > /tmp/opencode/sp07-trunc.z80
for f in /tmp/opencode/nope.z80 /tmp/opencode/nope.tap /tmp/opencode/sp07-trunc.z80 /tmp/opencode/nope.xyz; do
	err=$("$bin" spectrum "$f" 2>&1)
	rc=$?
	printf 'error %s: rc=%s %s\n' "$f" "$rc" "$err" >>"$log"
	[ $rc -eq 1 ] || fail "spectrum $f exited $rc, not 1"
	[ "$(printf '%s\n' "$err" | wc -l)" -eq 1 ] || fail "spectrum $f gave $(printf '%s\n' "$err" | wc -l) lines, not one"
	printf '%s\n' "$err" | grep -qi panic && fail "spectrum $f panicked"
done

# 2. Ctrl-] quits from anywhere and leaves the terminal as it was.
printf 'sleep 2\nsend \x1d\n' | TERM=xterm-256color \
	python3 "$REPO_DIR/checks/pty_drive.py" "$EVIDENCE/sp07-quit.txt" 8 -- \
	"$bin" spectrum >>"$log" 2>&1
rc=$?
printf 'quit pty: rc=%s\n' "$rc" >>"$log"
[ $rc -eq 0 ] || fail "Ctrl-] did not quit the session (pty rc $rc)"

# 3. README and TRY-IT cover the Spectrum.
grep -qi spectrum "$REPO_DIR/README.md" || fail "README.md has no Spectrum coverage"
grep -qi spectrum "$REPO_DIR/TRY-IT.md" || fail "TRY-IT.md has no Spectrum coverage"

# 4. CI green including the existing checks: ci.yml parses and runs the
#    Spectrum headless outcomes plus ./verify.sh (comments stripped).
python3 -c "import yaml; yaml.safe_load(open('$REPO_DIR/.github/workflows/ci.yml'))" 2>>"$log" \
	|| fail ".github/workflows/ci.yml does not parse"
ci=$(grep -v '^[[:space:]]*#' "$REPO_DIR/.github/workflows/ci.yml")
printf '%s\n' "$ci" | grep -Eq 'verify\.sh' || fail "ci.yml does not run ./verify.sh"
printf '%s\n' "$ci" | grep -Eq 'spectrum.*--headless|--headless.*spectrum|i8080 spectrum' \
	|| fail "ci.yml does not run the Spectrum headless outcomes"

# 5. The release binary builds and --help lists spectrum.
"$bin" --help 2>&1 | grep -q spectrum || fail "--help does not list spectrum"

# 6. The release proven locally (standing ruling): release.yml parses and a
#    local release build prints the manifest's own version.
python3 -c "import yaml; yaml.safe_load(open('$REPO_DIR/.github/workflows/release.yml'))" 2>>"$log" \
	|| fail ".github/workflows/release.yml does not parse"
v=$(sed -n 's/^version = "\([^"]*\)".*/\1/p' "$REPO_DIR/Cargo.toml" | head -n1)
{ [ -n "$v" ] && "$bin" --version 2>&1 | grep -q "$v"; } \
	|| fail "the release build does not print the manifest's version $v"

# 7. Fetched taps/PNGs and run-made snapshots stay out of git.
st=$(git -C "$REPO_DIR" status --porcelain)
printf 'git status: %s\n' "$st" >>"$log"
[ -z "$st" ] || fail "the tree is not clean after a fetch-and-run (git status: $st)"

# 8. Every pre-existing command still works: the gates of CHECKS.md.
# The serial loop ran past the loop's 10m limit, and a plain pool of 4 on
# the shared tree did not fix it, because the gates contend in three
# places: (a) the fetch_* caches in fixtures/ — fetch_zip/fetch_tar refill
# with a destructive `rm -rf` and fetch_fixture writes a shared `.part`
# file; (b) cargo's shared target-dir lock, serialising every gate that
# re-runs ./verify.sh (sw01, cpm01 and m01 — and sw01 re-runs cpm01-cpm09
# itself, so a shared target makes its verify.sh builds queue behind each
# other instead of running); (c) evidence — sw01's nested cpm01-cpm08
# gates truncate and append the very .git/openloop-evidence/<gate>.txt
# files the top-level gates are using. So: pre-warm the builds and
# pre-fill + validate every fetch cache serially first, then give each
# gate a private git worktree (private git-dir, hence private evidence),
# a hardlinked copy of fixtures/ as its Z_FIXTURES (and its
# $REPO_DIR/fixtures), and a hardlinked copy of target/ as its
# CARGO_TARGET_DIR (symlinked as ./target so gates that run
# ./target/release/i8080 from the repo root still work). All isolation
# is prepared before any gate launches, so no gate's cargo writes race a
# later `cp -al`. Gates keep their own ./verify.sh calls untouched, their
# `rc == 0` and `: PASS` checks, and their line in the evidence log, in
# the original gate order; every launched gate is waited for and a failed
# gate is reported, never skipped. The pre-warm also builds the test
# binaries (`cargo test --no-run`): ./verify.sh is ~190s warm, mostly
# test execution, and a gate whose hardlinked target copy still has to
# compile the test suite pays that build again. With the binaries built
# here, each gate's verify.sh only executes them.
( cd "$REPO_DIR" && cargo fmt --all -- --check \
	&& cargo build --workspace --all-targets \
	&& cargo clippy --workspace --all-targets -- -D warnings \
	&& cargo test --workspace --no-run \
	&& cargo build --release --workspace --all-targets ) >>"$log" 2>&1 \
	|| fail "pre-warm build failed (see $log)"
# games/*.bin are gitignored build output some gates/tests require in
# the repo root; the pre-warm's build.rs wrote them next to the .asm
# source, and prepare_gate hardlinks them into each worktree (a fresh
# checkout has only the source, and a fresh cargo fingerprint in the
# gate would not re-run build.rs to recreate them).

fetch_fixture BBCBASIC.COM https://raw.githubusercontent.com/rtrussell/BBCZ80/master/bin/cpm/BBCBASIC.COM >/dev/null 2>&1
fetch_fixture CPUTEST.COM https://altairclone.com/downloads/cpu_tests/CPUTEST.COM >/dev/null 2>&1
fetch_fixture TST8080.ASM https://altairclone.com/downloads/cpu_tests/TST8080.ASM >/dev/null 2>&1
fetch_fixture TST8080.COM https://altairclone.com/downloads/cpu_tests/TST8080.COM >/dev/null 2>&1
fetch_fixture TST8080.PRN https://altairclone.com/downloads/cpu_tests/TST8080.PRN >/dev/null 2>&1
fetch_fixture 8080EXM.COM https://altairclone.com/downloads/cpu_tests/8080EXM.COM >/dev/null 2>&1
fetch_fixture 8080PRE.COM https://altairclone.com/downloads/cpu_tests/8080PRE.COM >/dev/null 2>&1
fetch_fixture ZEXDOC.COM https://raw.githubusercontent.com/anotherlin/z80emu/master/testfiles/zexdoc.com >/dev/null 2>&1
fetch_fixture ZEXALL.COM https://raw.githubusercontent.com/anotherlin/z80emu/master/testfiles/zexall.com >/dev/null 2>&1
fetch_zip cpm2-plm http://www.cpm.z80.de/download/cpm2-plm.zip >/dev/null 2>&1
fetch_zip 22srcimg http://www.cpm.z80.de/download/22srcimg.zip >/dev/null 2>&1
fetch_tar hitech https://github.com/agn453/HI-TECH-Z80-C/archive/refs/heads/master.tar.gz >/dev/null 2>&1
prefill_ok=1
for f in BBCBASIC.COM CPUTEST.COM TST8080.ASM TST8080.COM TST8080.PRN \
	8080EXM.COM 8080PRE.COM ZEXDOC.COM ZEXALL.COM; do
	[ -s "$FIXTURES/$f" ] || { printf 'prefill missing: %s\n' "$f" >>"$log"; prefill_ok=0; }
done
for d in cpm2-plm 22srcimg hitech; do
	[ -f "$FIXTURES/$d/.fetched" ] || { printf 'prefill missing: %s/.fetched\n' "$d" >>"$log"; prefill_ok=0; }
done
[ "$prefill_ok" = 1 ] || fail "fetch cache pre-fill incomplete (see $log)"

gatedir=$(mktemp -d /tmp/opencode/sp07-gates-XXXXXX) || fail "mktemp for gate outputs failed"
cleanup() {
	for wt in "$gatedir"/wt-*; do
		[ -d "$wt" ] && git -C "$REPO_DIR" worktree remove --force "$wt" >/dev/null 2>&1
	done
	rm -rf "$gatedir"
}
trap cleanup EXIT INT TERM

gates="sw01 sw02 sw03 sw04 sw05 sw06 sw07 \
cpm01 cpm02 cpm03 cpm04 cpm05 cpm06 cpm07 cpm08 \
m01 m02 m03 m04 m05 m06 m07 m08-fixed m09 m10 m11 m12 m13 \
z01 z02 z03 z04 z05 z06 z07 z08"
# prepare_gate GATE: private worktree, fixtures copy and target copy.
# A fresh checkout stamps every source with the current time, newer
# than the pre-warm artifacts in the hardlinked target copy, so cargo
# in the gate would rebuild the whole workspace (fmt/build/clippy/
# tests/release) instead of reusing it. Backdate the checkout to
# 2000-01-01 so every fingerprint sees the sources as older than the
# pre-warm artifacts and the gate's cargo invocations are no-ops.
prepare_gate() {
	wt=$gatedir/wt-$1
	tdir=$gatedir/target-$1
	git -C "$REPO_DIR" worktree add --detach --quiet "$wt" HEAD \
		|| fail "worktree for $1 failed"
	find "$wt" -exec touch -h -d @946684800 {} + \
		|| fail "backdating $1 worktree failed"
	cp -al "$REPO_DIR/fixtures" "$wt/fixtures" \
		|| fail "fixtures copy for $1 failed"
	cp -al "$REPO_DIR"/games/*.bin "$wt/games/" \
		|| fail "games/*.bin copy for $1 failed"
	cp -al "$REPO_DIR/target" "$tdir" \
		|| fail "target copy for $1 failed"
	ln -s "$tdir" "$wt/target" || fail "target symlink for $1 failed"
	# Private TMPDIR: the test suite's scratch paths are pid-unique,
	# but anything else honouring TMPDIR must not share /tmp either.
	mkdir -p "$gatedir/tmp-$1" || fail "tmp dir for $1 failed"
}
git -C "$REPO_DIR" worktree prune >/dev/null 2>&1 || true
for g in $gates; do prepare_gate "$g"; done

# One gate per CPU: a pool above nproc only oversubscribes the
# multi-threaded cargo test runs inside the verify.sh gates.
pool=$(nproc 2>/dev/null || printf '4')
case $pool in ''|*[!0-9]*) pool=4 ;; esac
[ "$pool" -ge 1 ] 2>/dev/null || pool=4
# Launch longest-first (the three ./verify.sh gates — sw01 also re-runs
# cpm01-cpm09 inside its own worktree — then the rest in original
# order) so the long tail drains early; the report loop below still
# walks $gates in the original order.
launch_order="sw01 cpm01 m01 sw02 sw03 sw04 sw05 sw06 sw07 \
cpm02 cpm03 cpm04 cpm05 cpm06 cpm07 cpm08 \
m02 m03 m04 m05 m06 m07 m08-fixed m09 m10 m11 m12 m13 \
z01 z02 z03 z04 z05 z06 z07 z08"
# Launch GATE in its worktree, saving output and rc; record the PID
# in $pids and the name in $running.
launch() {
	(
		cd "$gatedir/wt-$1" || exit 1
		CARGO_TARGET_DIR="$gatedir/target-$1" \
		Z_FIXTURES="$gatedir/wt-$1/fixtures" \
		TMPDIR="$gatedir/tmp-$1" \
			"$gatedir/wt-$1/checks/$1.sh" >"$gatedir/$1.out" 2>&1
		printf '%s\n' "$?" >"$gatedir/$1.rc"
	) &
	if [ -n "$pids" ]; then pids="$pids $!"; else pids=$!; fi
	if [ -n "$running" ]; then running="$running $1"; else running=$1; fi
}
# Prune $running to gates whose .rc file does not exist yet. Reaping
# the oldest PID instead would block the launch loop on the longest
# gate (sw01, ~430s with its nested cpm01) while finished slots sat
# idle; a finished gate has written its .rc by construction, and the
# final bare `wait` reaps every PID regardless of order.
prune() {
	kept=
	for r in $running; do
		[ -f "$gatedir/$r.rc" ] || kept="${kept:+$kept }$r"
	done
	running=$kept
}
pids= running=
for g in $launch_order; do
	# Keep at most $pool running: prune finished gates, then wait
	# (briefly) for a slot if the pool is still full.
	while :; do
		prune
		[ "$(printf '%s' "$running" | wc -w)" -lt "$pool" ] && break
		sleep 2
	done
	launch "$g"
done
wait
failed=
for g in $gates; do
	rc=$(cat "$gatedir/$g.rc" 2>/dev/null || printf 'missing')
	printf 'gate %s: rc=%s\n' "$g" "$rc" >>"$log"
	if [ "$rc" != 0 ] || ! grep -q ': PASS' "$gatedir/$g.out" 2>/dev/null; then
		failed="$failed $g(rc=$rc)"
	fi
done
[ -z "$failed" ] || fail "pre-existing gates no longer pass:$failed (see $gatedir/*.out and $log)"

pass
