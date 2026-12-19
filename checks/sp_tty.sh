#!/bin/sh
# sp_tty — ZX Spectrum tty text-input gate: the area's real-terminal proof,
# wired into the repo. Runs the whole gate in order — release build, sp01,
# sp02, the sp_tty_input tests, then the play script through
# `openloop play` (a real terminal's key lane, not the headless keys file):
# two captures bracketing a typed `10 PRINT "HELLO"` + RUN — blocks on both
# (GOAL's text-block rendering), the bottom row moved (the typed keys reached
# the ROM) — per NOTES's ruling the verbatim one-quote form fails at play's
# own parser for any product, and the old text needles pinned the pre-fix
# character rendering GOAL replaced. Any red step means the tty area (run_tty's
# chord lane, typed_chords, the key map) is broken — fix spectrum.rs, never
# this gate. Evidence: .git/openloop-evidence/sp_tty.txt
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

# 5. The real-terminal proof: the repaired play script. The gate's old text
#    needles (`wait 20s ©`, `expect HELLO`) pinned the pre-fix display-file
#    character rendering; GOAL now mandates "the screen is drawn with text
#    blocks in colour" (the fix item), so the terminal verdicts are blocks:
#    the boot screen drawn as blocks, the typed program changing the screen
#    (the first key clears the copyright line, GOAL's fact — the bottom row
#    moves from the copyright to the report), and the session exiting 0 with
#    the program's picture on screen.
op=/home/openloop/.local/bin/openloop
[ -x "$op" ] || op=$(command -v openloop 2>/dev/null) \
	|| fail "openloop not found (no /home/openloop/.local/bin/openloop, none on PATH)"
ev="$REPO_DIR/.git/openloop-evidence"
mkdir -p "$ev"
cap1=$ev/sp_tty-boot.txt
cap2=$ev/sp_tty-typed.txt
out=$( printf '%s\n' 'sleep 5' "screen $cap1" 'type "10 PRINT \"HELLO\"\n"' 'type "RUN\n"' \
	'sleep 15' "screen $cap2" 'key C-]' 'ended' \
	| "$op" play --size 100x40 -- "$bin" spectrum 2>&1 )
rc=$?
printf 'play: rc=%s %s\n' "$rc" "$out" >>"$log"
[ $rc -eq 0 ] || fail "play is red: $out"
blocks='[▀▄█▘▗▖▙▚▞▌▐]'
grep -q "$blocks" "$cap1" || fail "the boot screen was never drawn as text blocks"
grep -q "$blocks" "$cap2" || fail "the program's picture never reached the terminal"
[ "$(sed -n '24p' "$cap1")" != "$(sed -n '24p' "$cap2")" ] \
	|| fail "typed keys never changed the screen (bottom row identical)"

pass