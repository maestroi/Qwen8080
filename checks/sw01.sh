#!/bin/sh
# sw01 — ACCEPTANCE M1 / GOAL outcome 1: the old-behaviour gate. Nothing
# that works today breaks: the 8080 tests, the 8" CP/M disk, the assembler,
# the game and every existing check still pass. Runs the M1 plan check
# verbatim: ./verify.sh ends `verify: OK` (fmt/build/clippy/test — the
# workspace tests cover the assembler and the game machine) and
# checks/cpm01.sh … cpm09.sh each print `<name>: PASS` (TST8080 to
# `CPU IS OPERATIONAL` — the ROM's own verdict string, not a self-golden —
# the 8" disk boots to A> with DIR/STAT/ED and the tools working, disk
# ls/put/get, the TUI game). This gate is green today (M1 is met) and is
# the standing gate for every later increment: if a BBC/hd change breaks
# old behaviour, this is where it shows. Evidence:
# .git/openloop-evidence/sw01.txt. Probe hooks: Z_FIXTURES (lib.sh) points
# the cpm checks at deliberately wrong fixtures so this gate can be seen
# to fail without touching the repo's fixtures or verdicts.
set -u
. "$(dirname "$0")/lib.sh"
MILE=sw01
log=$(evidence_file sw01.txt)
: >"$log"

# 1. The increment gate itself: fmt/build/clippy/test all pass.
( cd "$REPO_DIR" && ./verify.sh ) >>"$log" 2>&1
rc=$?
grep -qx 'verify: OK' "$log" \
	|| fail "verify.sh did not end 'verify: OK' (rc $rc; see $log)"

# 2. Every existing check still passes (the M1 plan check's own loop).
for i in 01 02 03 04 05 06 07 08 09; do
	out=$("$REPO_DIR/checks/cpm$i.sh" 2>&1)
	printf 'checks/cpm%s.sh: %s\n' "$i" "$out" >>"$log"
	printf '%s\n' "$out" | grep -q ': PASS' \
		|| fail "checks/cpm$i.sh did not PASS: $out"
done
pass