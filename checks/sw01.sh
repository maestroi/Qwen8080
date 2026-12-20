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

# Launch cpm09 first, behind the top verify below: its fresh-clone
# ./verify.sh builds in the clone's own target (independent of this
# tree's), so its ~150s cold build overlaps the top verify's ~190s
# test run instead of only overlapping the nested cpm01 verify —
# measured at HEAD (sp07, de-duplicated): sw01 alone took 550s and
# sp07 640s, the two long verifies back-to-back plus the nested
# max(cpm01, cpm09). Every clause of cpm09 still runs in full; the
# report below still waits for it and walks 01..09 in order.
# CARGO_BUILD_JOBS=2: measured alone it costs only 10s (162s vs
# 152s at 4 jobs — its compile is dependency-sequential, not
# CPU-parallel-bound), and at 2 jobs it shares the machine with the
# top verify's parallel test execution instead of saturating it.
scratch=$(mktemp -d "${TMPDIR:-/tmp}/sw01-gates-XXXXXX") \
	|| fail "mktemp for nested gate outputs failed"
trap 'rm -rf "$scratch"' EXIT INT TERM
( CARGO_BUILD_JOBS=2 "$REPO_DIR/checks/cpm09.sh" >"$scratch/09.out" 2>&1
  printf '%s\n' "$?" >"$scratch/09.rc" ) &
cpm09_pid=$!

# 1. The increment gate itself: fmt/build/clippy/test all pass.
( cd "$REPO_DIR" && ./verify.sh ) >>"$log" 2>&1
rc=$?
if [ "$rc" -ne 0 ] || ! grep -qx 'verify: OK' "$log"; then
	kill "$cpm09_pid" 2>/dev/null || true
	wait "$cpm09_pid" 2>/dev/null || true
	fail "verify.sh did not end 'verify: OK' (rc $rc; see $log)"
fi

# 2. Every existing check still passes (the M1 plan check's own loop).
# The eight remaining gates write distinct fixtures/<gate>.* and
# evidence <gate>.txt files and only read the pre-filled fetch
# caches, so they run under a bounded pool (longest first: cpm01
# re-runs ./verify.sh) instead of serially — serial, this loop
# alone took ~7 minutes and pushed sp07's gate phase past 600s.
# Every gate still runs in full (cpm01 keeps its own ./verify.sh),
# every launched gate is waited for, and the report below walks
# 01..09 in the original order, failing on the first gate without
# ': PASS'. Pool 2, not 4: cpm01's ./verify.sh already saturates
# the machine with parallel tests, and a wider pool stretched the
# long gates under the boots; the remaining gates are short (6-53s)
# and run under cpm01.
pool=2
running=
for i in 01 05 07 02 03 04 06 08; do
	while :; do
		kept=
		for r in $running; do
			[ -f "$scratch/$r.rc" ] || kept="${kept:+$kept }$r"
		done
		running=$kept
		[ "$(printf '%s' "$running" | wc -w)" -lt "$pool" ] && break
		sleep 2
	done
	( "$REPO_DIR/checks/cpm$i.sh" >"$scratch/$i.out" 2>&1
	  printf '%s\n' "$?" >"$scratch/$i.rc" ) &
	running="${running:+$running }$i"
done
wait
wait "$cpm09_pid" 2>/dev/null || true
for i in 01 02 03 04 05 06 07 08 09; do
	out=$(cat "$scratch/$i.out" 2>/dev/null || printf 'missing')
	printf 'checks/cpm%s.sh: %s\n' "$i" "$out" >>"$log"
	printf '%s\n' "$out" | grep -q ': PASS' \
		|| fail "checks/cpm$i.sh did not PASS: $out"
done
pass