# Shared helpers for checks/mNN.sh and checks/cpmNN.sh (sourced, not run
# directly). Each milestone script: sets MILE, fetches its fixtures, runs the
# real product command, writes evidence to .git/openloop-evidence/<MILE>.*,
# and prints "<MILE>: PASS" or "<MILE>: FAIL: why" (exit 0/1).

# Z_REPO override (probe hook, Z_FIXTURES precedent): points every gate at a
# fixture repo so a gate's defect naming can be regression-tested (checks/
# test_cpm09.py) without touching the real repo's state. Default unchanged.
REPO_DIR=${Z_REPO:-$(cd "$(dirname "$0")/.." && pwd)}
# Z_FIXTURES override (probe hook, tryit.sh target-arg precedent): points
# fetch_fixture at a directory of deliberately wrong fixtures so a check can
# be seen to fail without touching the repo's fixtures/ or its verdicts.
FIXTURES=${Z_FIXTURES:-$REPO_DIR/fixtures}
EVIDENCE=$(git -C "$REPO_DIR" rev-parse --absolute-git-dir)/openloop-evidence
mkdir -p "$FIXTURES" "$EVIDENCE"

# fetch_fixture NAME URL — cached in the gitignored fixtures/ dir; echoes path.
# URLs come from REFERENCES.md; fixtures are test data, never executables.
fetch_fixture() {
	dest=$FIXTURES/$1
	if [ ! -s "$dest" ]; then
		curl -fsSL --retry 2 --max-time 300 -o "$dest.part" "$2" \
			&& mv "$dest.part" "$dest" \
			|| { rm -f "$dest.part"; return 1; }
	fi
	printf '%s\n' "$dest"
}

# fetch_zip NAME URL — download a zip into fixtures/NAME/ (cached via a
# .fetched marker) and extract it there. The cpm.z80.de zips are http-only
# (expired certificate; DIRECTION ruling: fetch with curl over http).
fetch_zip() {
	dir=$FIXTURES/$1
	if [ ! -f "$dir/.fetched" ]; then
		rm -rf "$dir" && mkdir -p "$dir" || return 1
		curl -fsSL --retry 2 --max-time 300 -o "$dir/$1.zip" "$2" \
			&& unzip -q -o "$dir/$1.zip" -d "$dir" \
			&& touch "$dir/.fetched" \
			|| { rm -rf "$dir"; return 1; }
	fi
	printf '%s\n' "$dir"
}

# fetch_tar NAME URL — download a tar.gz into fixtures/NAME/ (cached via a
# .fetched marker) and extract it there; echoes the extract dir. Used for
# the HI-TECH C dist (agn453/HI-TECH-Z80-C master.tar.gz) — data, never run.
fetch_tar() {
	dir=$FIXTURES/$1
	if [ ! -f "$dir/.fetched" ]; then
		rm -rf "$dir" && mkdir -p "$dir" || return 1
		curl -fsSL --retry 2 --max-time 300 -o "$dir/$1.tar.gz" "$2" \
			&& tar -xzf "$dir/$1.tar.gz" -C "$dir" \
			&& touch "$dir/.fetched" \
			|| { rm -rf "$dir"; return 1; }
	fi
	printf '%s\n' "$dir"
}

# ensure_release — build the release binary from current source (never trust
# a stale one) and echo its path.
ensure_release() {
	( cd "$REPO_DIR" && cargo build -q -p i8080-cli --release ) || return 1
	printf '%s\n' "$REPO_DIR/target/release/i8080"
}

# evidence_file NAME — path of this check's evidence file (overwritten each run).
evidence_file() { printf '%s\n' "$EVIDENCE/$1"; }

pass() { printf '%s: PASS\n' "$MILE"; exit 0; }
fail() { printf '%s: FAIL: %s\n' "$MILE" "$1"; exit 1; }

# run_cli ARGS... — the real product command (quiet so cargo noise cannot
# pollute output-line-count checks); stdout+stderr captured by the caller.
run_cli() {
	( cd "$REPO_DIR" && exec cargo run -q -p i8080-cli --release -- "$@" )
}
