#!/bin/sh
# sp_tty — ZX Spectrum tty text-input gate: the area's real-terminal proof,
# wired into the repo. Runs the whole gate in order — release build, sp01,
# sp02, the sp_tty_input tests, then the repaired play script through
# `openloop play` (a real terminal's key lane, not the headless keys file):
# two quotes, `wait 20s 0 OK` + `expect 0 OK, 10:1` + `expect HELLO` — per
# NOTES's ruling the verbatim one-quote form fails at play's own parser for
# any product, and `wait HELLO` races the edit line's own HELLO mid-typing.
# Any red step means the tty area (run_tty's chord lane, typed_chords, the
# key map) is broken — fix spectrum.rs, never this gate.
# Evidence: .git/openloop-evidence/sp_tty.txt
set -u
. "$(dirname "$0")/lib.sh"
MILE=sp_tty
log=$(evidence_file sp_tty.txt)
: >"$log"

# 1. Build from current source (never trust a stale binary).
bin=$(ensure_release) || fail "release build failed (see $log)"
printf 'build: %s\n' "$bin" >>"$log"

# 2/3. The headless milestone gates, unedited.
sh "$REPO_DIR/checks/sp01.sh" >>"$log" 2>&1 || fail "sp01 is red (see $log)"
sh "$REPO_DIR/checks/sp02.sh" >>"$log" 2>&1 || fail "sp02 is red (see $log)"

# 4. The tty input behaviours (tests/sp_tty_input.rs).
( cd "$REPO_DIR" && cargo test -q -p i8080-cli --test sp_tty_input ) >>"$log" 2>&1 \
	|| fail "sp_tty_input tests are red (see $log)"

# 5. The real-terminal proof: the repaired play script.
op=/home/openloop/.local/bin/openloop
[ -x "$op" ] || op=$(command -v openloop 2>/dev/null) \
	|| fail "openloop not found (no /home/openloop/.local/bin/openloop, none on PATH)"
out=$( printf '%s\n' 'wait 20s ©' 'type "10 PRINT \"HELLO\"\n"' 'type "RUN\n"' \
	'wait 20s 0 OK' 'expect 0 OK, 10:1' 'expect HELLO' 'key C-]' 'ended' \
	| "$op" play --size 100x40 -- "$bin" spectrum 2>&1 )
rc=$?
printf 'play: rc=%s %s\n' "$rc" "$out" >>"$log"
[ $rc -eq 0 ] || fail "play is red: $out"

pass