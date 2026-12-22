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
# The serial loop ran past the loop's 10m limit, and a plain pool on the
# shared tree did not fix it, because the gates contend in three places:
# (a) the fetch_* caches in fixtures/ — fetch_zip/fetch_tar refill with a
# destructive `rm -rf` and fetch_fixture writes a shared `.part` file, so
# parallel gates refetch into each other; (b) cargo's shared target-dir
# lock, serialising every gate that re-runs ./verify.sh (sw01 and m01 —
# and sw01 re-runs cpm01-cpm09 itself, so a shared target makes its
# verify.sh builds queue behind each other instead of running); (c)
# evidence and fixture writes — sw01's nested cpm01-cpm09 gates truncate
# and append the very .git/openloop-evidence/<gate>.txt files and
# $REPO_DIR/fixtures/<gate>.img files a top-level launch of the same
# gate would use.
# De-duplication (this increment): cpm01-cpm08 are NOT launched
# top-level at all. sw01 already runs checks/cpm01.sh…cpm09.sh in
# full through its nested pool (cpm01 keeping its own ./verify.sh),
# so launching them again top-level ran eight gates twice and
# ./verify.sh three times in one sp07 run — duplicated CPU work, not
# contention, is what pushed the aggregate past 600s (measured at
# HEAD: rc 0 in 699s). sp07 therefore launches every gate once: it
# waits for sw01's PID and harvests sw01's fresh same-run evidence —
# the sw01.txt written into sw01's private worktree git-dir after
# sp07 started (checked newer than a marker stamped just before
# launch, never a stale file) — for each cpm01-cpm08 `cpmNN: PASS`
# line, failing if sw01's rc is non-zero or any such line is
# missing. cpm09, which sp07 never launched top-level, rides the
# same nested run. Every sub-gate still runs in full with its own
# ./verify.sh; only the duplicate launches (and the cpm01
# pre-build) are dropped.
# So: pre-warm the builds and pre-fill + validate every fetch cache
# serially first (failures are fatal here, never swallowed, so no gate
# ever refetches into a shared cache), then isolate per gate before any
# gate launches:
#   - worktree gates (sw01, m01, z05, z07): a
#     private git worktree (private git-dir, hence private evidence),
#     a private REAL copy of fixtures/ (a hardlink copy would let a
#     gate's mkdisk/asm write through into the main tree and into a
#     parallel gate's copy), a backdated checkout so cargo reuses the
#     pre-warm fingerprints, and a private TMPDIR. The two
#     ./verify.sh gates additionally get a private hardlinked copy of
#     target/ symlinked as ./target (hardlinks are read-mostly here:
#     backdated sources mean no rebuilds, so nothing writes through).
#     sw01's nested cpm01-cpm09 inherit its worktree, fixtures and
#     target, so they stay inside sw01's isolation; sw01 runs its
#     nested loop under its own bounded pool (see checks/sw01.sh),
#     which is what keeps sw01 itself inside the time budget: serial,
#     its two ./verify.sh runs plus cpm02-cpm09 took ~10 minutes.
#   - fixture gates (m07, m08-fixed, m12, z02) address fixtures only
#     through $FIXTURES: a private real copy as Z_FIXTURES, run in the
#     main tree with the pre-warmed shared target (their cargo
#     invocations are no-op builds against it).
#   - every other gate only reads fixtures, greps the tree, or runs a
#     no-op cargo build/test against the pre-warmed shared target, and
#     writes only its own distinct evidence file: it runs in the main
#     tree with a private TMPDIR.
# Gates keep their own ./verify.sh calls untouched, their `rc == 0` and
# `: PASS` checks, and their line in the evidence log, in the original
# gate order; every launched gate is waited for and a failed gate is
# reported, never skipped. Launch is longest-first (the ./verify.sh
# gates, then z07, then the rest in original order; z05 is deferred
# until the heavy gates drain, see below) so the long
# tail drains early; the report loop still walks $gates in the
# original order.
# The pre-warm builds every artifact ./verify.sh touches, and the
# verify gates' pre-builds repeat those phases in their worktrees:
# ./verify.sh is ~190s warm, almost all test execution, and a gate
# whose target copy still has to compile (or clippy-check) anything
# pays that build again — and a rebuild phase can delete a test
# binary it deems fresh and never recreate it. With every phase
# pre-built, each gate's verify.sh only executes test binaries.
( cd "$REPO_DIR" && cargo fmt --all -- --check \
	&& cargo build --workspace --all-targets \
	&& cargo clippy --workspace --all-targets -- -D warnings \
	&& cargo test --workspace --no-run \
	&& cargo build --release --workspace --all-targets ) >>"$log" 2>&1 \
	|| fail "pre-warm build failed (see $log)"

# Strict pre-fill: every fetch runs serially now, a failed fetch is
# fatal (no >/dev/null, no || true), and the caches are validated
# before any gate starts — a gate must never be the one to refetch.
fetch_fixture BBCBASIC.COM https://raw.githubusercontent.com/rtrussell/BBCZ80/master/bin/cpm/BBCBASIC.COM >/dev/null \
	|| fail "pre-fill fetch failed: BBCBASIC.COM"
fetch_fixture CPUTEST.COM https://altairclone.com/downloads/cpu_tests/CPUTEST.COM >/dev/null \
	|| fail "pre-fill fetch failed: CPUTEST.COM"
fetch_fixture TST8080.ASM https://altairclone.com/downloads/cpu_tests/TST8080.ASM >/dev/null \
	|| fail "pre-fill fetch failed: TST8080.ASM"
fetch_fixture TST8080.COM https://altairclone.com/downloads/cpu_tests/TST8080.COM >/dev/null \
	|| fail "pre-fill fetch failed: TST8080.COM"
fetch_fixture TST8080.PRN https://altairclone.com/downloads/cpu_tests/TST8080.PRN >/dev/null \
	|| fail "pre-fill fetch failed: TST8080.PRN"
fetch_fixture 8080EXM.COM https://altairclone.com/downloads/cpu_tests/8080EXM.COM >/dev/null \
	|| fail "pre-fill fetch failed: 8080EXM.COM"
fetch_fixture 8080PRE.COM https://altairclone.com/downloads/cpu_tests/8080PRE.COM >/dev/null \
	|| fail "pre-fill fetch failed: 8080PRE.COM"
fetch_fixture ZEXDOC.COM https://raw.githubusercontent.com/anotherlin/z80emu/master/testfiles/zexdoc.com >/dev/null \
	|| fail "pre-fill fetch failed: ZEXDOC.COM"
fetch_fixture ZEXALL.COM https://raw.githubusercontent.com/anotherlin/z80emu/master/testfiles/zexall.com >/dev/null \
	|| fail "pre-fill fetch failed: ZEXALL.COM"
fetch_zip cpm2-plm http://www.cpm.z80.de/download/cpm2-plm.zip >/dev/null \
	|| fail "pre-fill fetch failed: cpm2-plm"
fetch_zip 22srcimg http://www.cpm.z80.de/download/22srcimg.zip >/dev/null \
	|| fail "pre-fill fetch failed: 22srcimg"
fetch_tar hitech https://github.com/agn453/HI-TECH-Z80-C/archive/refs/heads/master.tar.gz >/dev/null \
	|| fail "pre-fill fetch failed: hitech"
prefill_ok=1
for f in BBCBASIC.COM CPUTEST.COM TST8080.ASM TST8080.COM TST8080.PRN \
	8080EXM.COM 8080PRE.COM ZEXDOC.COM ZEXALL.COM; do
	[ -s "$FIXTURES/$f" ] || { printf 'prefill missing: %s\n' "$f" >>"$log"; prefill_ok=0; }
done
for d in cpm2-plm 22srcimg hitech; do
	[ -f "$FIXTURES/$d/.fetched" ] && [ -n "$(find "$FIXTURES/$d" -type f -print -quit)" ] \
		|| { printf 'prefill missing or empty: %s\n' "$d" >>"$log"; prefill_ok=0; }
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
# prepare_worktree GATE [TARGET]: private worktree, a private REAL copy
# of fixtures/, a backdated checkout, a private TMPDIR, and (for the
# ./verify.sh gates, when TARGET is given) a hardlinked copy of
# target/. A fresh checkout stamps every source with the current time,
# newer than the pre-warm artifacts, so cargo in the gate would rebuild
# the whole workspace instead of reusing it. Backdating the checkout
# to 2000-01-01 makes every fingerprint see the sources as older than
# the pre-warm artifacts and the gate's cargo invocations are no-ops.
prepare_worktree() {
	wt=$gatedir/wt-$1
	git -C "$REPO_DIR" worktree add --detach --quiet "$wt" HEAD \
		|| fail "worktree for $1 failed"
	find "$wt" -exec touch -h -d @946684800 {} + \
		|| fail "backdating $1 worktree failed"
	cp -a "$REPO_DIR/fixtures" "$wt/fixtures" \
		|| fail "fixtures copy for $1 failed"
	if [ -n "${2:-}" ]; then
		tdir=$gatedir/target-$1
		cp -al "$REPO_DIR/target" "$tdir" \
			|| fail "target copy for $1 failed"
	else
		# ensure_release returns $REPO_DIR/target/release/i8080,
		# so a worktree without a ./target symlink breaks every
		# gate that uses its binary.
		tdir=$REPO_DIR/target
	fi
	ln -s "$tdir" "$wt/target" || fail "target symlink for $1 failed"
	cp -al "$REPO_DIR"/games/*.bin "$wt/games/" \
		|| fail "games/*.bin copy for $1 failed"
	mkdir -p "$gatedir/tmp-$1" || fail "tmp dir for $1 failed"
	if [ -n "${2:-}" ]; then
		# Pre-build this worktree's artifacts now, running the
		# exact phases ./verify.sh runs (fmt, build, clippy, test
		# --no-run) plus the release build. The hardlinked copy
		# was built from $REPO_DIR, whose path the fingerprints
		# record, so the first cargo invocation in the worktree
		# rebuilds i8080-cli — and a verify.sh build phase that
		# rebuilds can delete a test binary it deems fresh and
		# never recreate it (seen: sp_tty_cast_load "never
		# executed"). Building every phase here makes each
		# verify.sh invocation a pure no-op build + test run.
		# The two pre-builds run in parallel.
		# No release phase here: verify.sh builds debug only, and the
		# nested gates' ensure_release builds just the cli release
		# binary (~10s, once) on demand. Pre-building every release
		# target in two worktrees cost more than that build saves.
		( cd "$wt" && CARGO_TARGET_DIR="$gatedir/target-$1" \
			cargo fmt --all -- --check \
			&& CARGO_TARGET_DIR="$gatedir/target-$1" \
				cargo build --workspace --all-targets -q \
			&& CARGO_TARGET_DIR="$gatedir/target-$1" \
				cargo clippy --workspace --all-targets -- -D warnings \
			&& CARGO_TARGET_DIR="$gatedir/target-$1" \
				cargo test --workspace --no-run -q \
			&& printf '0\n' >"$gatedir/$1.prebuilt" \
			|| printf '1\n' >"$gatedir/$1.prebuilt" ) &
		prebuild_pids="${prebuild_pids:+$prebuild_pids }$!"
	fi
}
git -C "$REPO_DIR" worktree prune >/dev/null 2>&1 || true
prebuild_pids=
prepare_worktree sw01 target
prepare_worktree m01 target
prepare_worktree z05
prepare_worktree z07
# prepare_fixtures GATE: private real fixtures copy as Z_FIXTURES for
# gates that address fixtures only through $FIXTURES.
prepare_fixtures() {
	cp -a "$REPO_DIR/fixtures" "$gatedir/fixtures-$1" \
		|| fail "fixtures copy for $1 failed"
	mkdir -p "$gatedir/tmp-$1" || fail "tmp dir for $1 failed"
}
prepare_fixtures m07
prepare_fixtures m08-fixed
prepare_fixtures m12
prepare_fixtures z02
# Read-only gates need only a private TMPDIR.
for g in sw02 sw03 sw04 sw05 sw06 sw07 m02 m03 m04 m05 m06 m09 m10 m11 m13 \
	z01 z03 z04 z06 z08; do
	mkdir -p "$gatedir/tmp-$g" || fail "tmp dir for $g failed"
done
# All isolation is prepared before any gate launches. The
# pre-build wait sits after the z07 launch below: z07 needs no
# pre-build (its worktree has no private target; ensure_release is
# a no-op against the pre-warmed shared target), so its
# single-threaded headless runs overlap the two pre-builds instead
# of starting only after they drain.

# One gate per CPU: a pool above nproc only oversubscribes the
# multi-threaded cargo test runs inside the verify.sh gates.
pool=$(nproc 2>/dev/null || printf '4')
case $pool in ''|*[!0-9]*) pool=4 ;; esac
[ "$pool" -ge 1 ] 2>/dev/null || pool=4
# sw01's evidence: its private worktree git-dir (fresh this run, so
# no stale sw01.txt can exist), resolved by git rather than guessed —
# a second worktree of the same name gets a suffixed git-dir.
sw01_log=$(git -C "$gatedir/wt-sw01" rev-parse --absolute-git-dir \
	|| fail "cannot resolve sw01 worktree git-dir")/openloop-evidence/sw01.txt
# Freshness marker: stamped just before any gate launches. A harvest
# below only trusts a sw01.txt not older than this marker.
: >"$gatedir/sw01.start" || fail "cannot stamp sw01 freshness marker"
# Launch longest-first (the two ./verify.sh gates — sw01 also re-runs
# cpm01-cpm09 inside its own worktree — then the rest in original
# order) so the long tail drains early; the report loop below still
# walks $gates in the original order. cpm01-cpm08 have no top-level
# launch: they are harvested from sw01's nested run (see report).
# z07 comes early: the two ./verify.sh gates hold pool slots for
# minutes, and launching z07 last left it starting only after they
# drained, pushing the total past 600s. All of these are
# single-threaded emulator runs that overlap the verify gates'
# real-time pty tests well.
# z05 is NOT in launch_order: it is deferred until the FIRST of
# sw01/m01/z07 has drained (see below). z05 passes alone but failed
# inside sp07 (rc=1, 141s, 2026-12-21 evidence) under the parallel
# launch: its tmux ZEXDOC/ZEXALL run uses a fixed 4s boot wait and
# 120s per-program polls, and with the pool saturated by the three
# worktree gates (sw01/m01/z07, 338-430s each on 4 CPUs) the guest
# falls behind those fixed waits. Deferring until all three drained
# fixed that but serialized z05 behind the longest heavy (641s
# total, every gate green), so the trigger is now the first heavy
# .rc: at most two heavies remain alongside z05, with no assertion,
# sub-gate or gate dropped.
launch_order="sw01 m01 sw02 sw03 sw04 sw05 sw06 sw07 \
m02 m03 m04 m05 m06 m07 m08-fixed m09 m10 m11 m12 m13 \
z01 z02 z03 z04 z06 z08"
# Launch GATE, saving output and rc; record the PID in $pids and the
# name in $running. Worktree gates run in their worktree with private
# fixtures and a private ./target (the symlink prepare_worktree made
# to the gate's own target copy, or the pre-warmed shared target for
# the non-verify gates). CARGO_TARGET_DIR is NOT exported for
# worktree gates: it would leak into nested gates that run ./verify.sh
# in a fresh clone (sw01's nested cpm09), whose
# m9_game_build test expects the build under that clone's own
# ./target and fails when the build went elsewhere. The ./target
# symlink gives the same isolation without the leak; fixtures gates
# run in the main tree with a private Z_FIXTURES; all other gates run
# in the main tree against the pre-warmed shared target. Every gate
# gets a private TMPDIR.
launch() {
	case $1 in
	sw01|m01)
		(
			_t0=$(date +%s)
			cd "$gatedir/wt-$1" || exit 1
			Z_FIXTURES="$gatedir/wt-$1/fixtures" \
			TMPDIR="$gatedir/tmp-$1" \
				"$gatedir/wt-$1/checks/$1.sh" >"$gatedir/$1.out" 2>&1
			_rc=$?
			printf '%s\n' "$_rc" >"$gatedir/$1.rc"
			printf '%s\n' "$(($(date +%s) - _t0))" >"$gatedir/$1.elapsed"
		) &
		;;
	z05|z07)
		(
			_t0=$(date +%s)
			cd "$gatedir/wt-$1" || exit 1
			Z_FIXTURES="$gatedir/wt-$1/fixtures" \
			TMPDIR="$gatedir/tmp-$1" \
				"$gatedir/wt-$1/checks/$1.sh" >"$gatedir/$1.out" 2>&1
			_rc=$?
			printf '%s\n' "$_rc" >"$gatedir/$1.rc"
			printf '%s\n' "$(($(date +%s) - _t0))" >"$gatedir/$1.elapsed"
		) &
		;;
	m07|m08-fixed|m12|z02)
		(
			_t0=$(date +%s)
			CARGO_TARGET_DIR="$REPO_DIR/target" \
			Z_FIXTURES="$gatedir/fixtures-$1" \
			TMPDIR="$gatedir/tmp-$1" \
				"$REPO_DIR/checks/$1.sh" >"$gatedir/$1.out" 2>&1
			_rc=$?
			printf '%s\n' "$_rc" >"$gatedir/$1.rc"
			printf '%s\n' "$(($(date +%s) - _t0))" >"$gatedir/$1.elapsed"
		) &
		;;
	*)
		(
			_t0=$(date +%s)
			CARGO_TARGET_DIR="$REPO_DIR/target" \
			TMPDIR="$gatedir/tmp-$1" \
				"$REPO_DIR/checks/$1.sh" >"$gatedir/$1.out" 2>&1
			_rc=$?
			printf '%s\n' "$_rc" >"$gatedir/$1.rc"
			printf '%s\n' "$(($(date +%s) - _t0))" >"$gatedir/$1.elapsed"
		) &
		;;
	esac
	if [ "$1" = sw01 ]; then sw01_pid=$!; fi
	if [ -n "$pids" ]; then pids="$pids $!"; else pids=$!; fi
	if [ -n "$running" ]; then running="$running $1"; else running=$1; fi
}
# Prune $running to gates whose .rc file does not exist yet. Reaping
# the oldest PID instead would block the launch loop on the longest
# gate (sw01, ~500s with its nested cpm01) while finished slots sat
# idle; a finished gate has written its .rc by construction, and the
# final bare `wait` reaps every PID regardless of order.
prune() {
	kept=
	for r in $running; do
		[ -f "$gatedir/$r.rc" ] || kept="${kept:+$kept }$r"
	done
	running=$kept
}
pids= running= sw01_pid= sw01_wait_rc=1
launch z07
# Wait for the verify gates' pre-builds and refuse to launch on a
# failed one (sw01/m01 must not start before their targets are ready).
wait $prebuild_pids
for g in sw01 m01; do
	[ "$(cat "$gatedir/$g.prebuilt" 2>/dev/null)" = 0 ] \
		|| fail "pre-build for $g failed"
done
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
# Defer z05 until the FIRST heavy gate has drained: poll for any
# heavy .rc file (written by each launch subshell before it exits).
# Waiting for all three serialized z05's ~163s behind the longest
# heavy (sw01 ~392s) plus pre-build/pre-warm — measured 641s total
# with every gate green. With one heavy gone, z05 (single-threaded
# tmux, one pool slot) runs alongside at most two heavies, well
# clear of the three-heavy saturation that failed it in
# 2026-12-21. A failed heavy gate still gets z05 launched — the
# report below fails on the heavy gate's rc, never by skipping z05.
heavy_done=0
while [ "$heavy_done" = 0 ]; do
	for heavy in sw01 m01 z07; do
		[ -f "$gatedir/$heavy.rc" ] && heavy_done=1 && break
	done
	[ "$heavy_done" = 1 ] || sleep 2
done
launch z05
# Harvest cpm01-cpm08 from sw01's nested run, so wait for sw01's own
# PID first (the bare `wait` below only reaps what is left) and keep
# its wait rc alongside its .rc file: either non-zero fails every
# harvested gate.
sw01_wait_rc=0
if [ -n "$sw01_pid" ]; then
	wait "$sw01_pid" || sw01_wait_rc=$?
fi
wait
sw01_rc=$(cat "$gatedir/sw01.rc" 2>/dev/null || printf 'missing')
failed=
for g in $gates; do
	case $g in
	cpm01|cpm02|cpm03|cpm04|cpm05|cpm06|cpm07|cpm08)
		# Harvested, not relaunched: sw01's nested run already ran
		# this gate in full (cpm01 with its own ./verify.sh).
		# Trust only a fresh same-run sw01.txt: not older than the
		# pre-launch marker, with sw01 rc 0, and holding this
		# gate's `cpmNN: PASS` line. Missing line or non-zero
		# sw01 rc fails the gate — never a skip.
		printf 'gate %s: harvested from sw01 (sw01 rc=%s, wait rc=%s)\n' \
			"$g" "$sw01_rc" "$sw01_wait_rc" >>"$log"
		if [ "$sw01_rc" != 0 ] || [ "$sw01_wait_rc" != 0 ] \
			|| [ ! -f "$sw01_log" ] \
			|| [ "$gatedir/sw01.start" -nt "$sw01_log" ] \
			|| ! grep -q "$g: PASS" "$sw01_log" 2>/dev/null; then
			failed="$failed $g(harvest from sw01)"
		fi
		;;
	*)
		rc=$(cat "$gatedir/$g.rc" 2>/dev/null || printf 'missing')
		printf 'gate %s: rc=%s elapsed=%ss\n' "$g" "$rc" "$(cat "$gatedir/$g.elapsed" 2>/dev/null || printf '?')" >>"$log"
		if [ "$rc" != 0 ] || ! grep -q ': PASS' "$gatedir/$g.out" 2>/dev/null; then
			failed="$failed $g(rc=$rc)"
		fi
		;;
	esac
done
[ -z "$failed" ] || fail "pre-existing gates no longer pass:$failed (see $gatedir/*.out and $log)"

pass
