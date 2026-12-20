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
# Run concurrently under a bounded pool of 4 (the serial loop ran past the
# loop's 10m limit). Gates write only their own evidence file and their
# own fixtures/<gate>-* paths (checked gate by gate: sw01-sw07, cpm01-cpm08,
# m01-m13, z01-z08) — no two write the same path — except the shared
# fetch_* caches in fixtures/, which fetch_zip/fetch_tar refill with a
# destructive `rm -rf` and fetch_fixture with a shared `.part` file. So
# pre-fill those caches serially first (cache hits afterwards, no gate
# refetches), then run the gates themselves in parallel. Cargo builds are
# serialised by cargo's own target-dir lock; ensure_release above has
# already built the release binary, so later builds are no-ops and no gate
# rewrites games/invaders.bin under another. Each gate keeps its own
# `rc == 0` and `: PASS` grep and its line in the evidence log, in the
# original gate order; a gate that fails is reported, not skipped.
fetch_fixture BBCBASIC.COM https://raw.githubusercontent.com/rtrussell/BBCZ80/master/bin/cpm/BBCBASIC.COM >/dev/null 2>&1 || true
fetch_fixture CPUTEST.COM https://altairclone.com/downloads/cpu_tests/CPUTEST.COM >/dev/null 2>&1 || true
fetch_fixture TST8080.ASM https://altairclone.com/downloads/cpu_tests/TST8080.ASM >/dev/null 2>&1 || true
fetch_fixture TST8080.COM https://altairclone.com/downloads/cpu_tests/TST8080.COM >/dev/null 2>&1 || true
fetch_fixture TST8080.PRN https://altairclone.com/downloads/cpu_tests/TST8080.PRN >/dev/null 2>&1 || true
fetch_fixture 8080EXM.COM https://altairclone.com/downloads/cpu_tests/8080EXM.COM >/dev/null 2>&1 || true
fetch_fixture 8080PRE.COM https://altairclone.com/downloads/cpu_tests/8080PRE.COM >/dev/null 2>&1 || true
fetch_fixture ZEXDOC.COM https://raw.githubusercontent.com/anotherlin/z80emu/master/testfiles/zexdoc.com >/dev/null 2>&1 || true
fetch_fixture ZEXALL.COM https://raw.githubusercontent.com/anotherlin/z80emu/master/testfiles/zexall.com >/dev/null 2>&1 || true
fetch_zip cpm2-plm http://www.cpm.z80.de/download/cpm2-plm.zip >/dev/null 2>&1 || true
fetch_zip 22srcimg http://www.cpm.z80.de/download/22srcimg.zip >/dev/null 2>&1 || true
fetch_tar hitech https://github.com/agn453/HI-TECH-Z80-C/archive/refs/heads/master.tar.gz >/dev/null 2>&1 || true

gatedir=$(mktemp -d /tmp/opencode/sp07-gates-XXXXXX) || fail "mktemp for gate outputs failed"
trap 'rm -rf "$gatedir"' EXIT INT TERM
pool=4
pids=
launch() { # launch GATE: run it, saving output and rc under $gatedir.
	(
		"$REPO_DIR/checks/$1.sh" >"$gatedir/$1.out" 2>&1
		printf '%s\n' "$?" >"$gatedir/$1.rc"
	) &
	# No leading space: ${pids%% *} on a leading-space list expands to
	# empty, so `wait "$oldest"` failed and the reap loop never shrank
	# the list (the pool spun until the loop's 10m kill).
	if [ -n "$pids" ]; then pids="$pids $!"; else pids=$!; fi
}
for g in sw01 sw02 sw03 sw04 sw05 sw06 sw07 \
	cpm01 cpm02 cpm03 cpm04 cpm05 cpm06 cpm07 cpm08 \
	m01 m02 m03 m04 m05 m06 m07 m08-fixed m09 m10 m11 m12 m13 \
	z01 z02 z03 z04 z05 z06 z07 z08; do
	# Keep at most $pool running: when full, reap the oldest launch first.
	while [ -n "$pids" ] && [ "$(printf '%s' "$pids" | wc -w)" -ge "$pool" ]; do
		oldest=${pids%% *} # whole string when it is the only pid
		wait "$oldest" || true
		case $pids in
			*' '*) pids=${pids#* } ;;
			*) pids= ;;
		esac
	done
	launch "$g"
done
wait
for g in sw01 sw02 sw03 sw04 sw05 sw06 sw07 \
	cpm01 cpm02 cpm03 cpm04 cpm05 cpm06 cpm07 cpm08 \
	m01 m02 m03 m04 m05 m06 m07 m08-fixed m09 m10 m11 m12 m13 \
	z01 z02 z03 z04 z05 z06 z07 z08; do
	rc=$(cat "$gatedir/$g.rc" 2>/dev/null || printf 'missing')
	printf 'gate %s: rc=%s\n' "$g" "$rc" >>"$log"
	{ [ "$rc" = 0 ] && grep -q ': PASS' "$gatedir/$g.out"; } \
		|| fail "the pre-existing gate $g no longer passes (rc $rc)"
done

pass
