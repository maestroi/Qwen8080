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
# The nine gates write distinct fixtures/<gate>.* and evidence
# <gate>.txt files and only read the pre-filled fetch caches, so they
# run under a bounded pool (longest first: cpm01 re-runs ./verify.sh,
# cpm09 builds a fresh clone) instead of serially — serial, this loop
# alone took ~7 minutes and pushed sp07's gate phase past 600s. Every
# gate still runs in full (cpm01 keeps its own ./verify.sh), every
# launched gate is waited for, and the report below walks 01..09 in
# the original order, failing on the first gate without ': PASS'.
# Pool 2, not 4: cpm01's ./verify.sh and cpm09's fresh-clone build
# (32 cold crates) already saturate the machine, and a 4-wide pool
# stretched cpm09 from 152s alone to 435s under the boots. The
# remaining gates are short (6-53s) and run under the two long ones.
# cpm09 launches with CARGO_BUILD_JOBS=2: measured alone it costs
# only 10s (162s vs 152s at 4 jobs — its compile is dependency-
# sequential, not CPU-parallel-bound), but at 4 jobs its cold build
# saturates all cores and stretches the concurrent cpm01 verify
# (the pair took ~350s under the old pool); at 2 jobs the two long
# gates progress side by side. cpm09 still runs its full fresh-clone
# ./verify.sh and every clause, unchanged.
pool=2
scratch=$(mktemp -d "${TMPDIR:-/tmp}/sw01-gates-XXXXXX") \
	|| fail "mktemp for nested gate outputs failed"
trap 'rm -rf "$scratch"' EXIT INT TERM
running=
for i in 01 09 05 07 02 03 04 06 08; do
	while :; do
		kept=
		for r in $running; do
			[ -f "$scratch/$r.rc" ] || kept="${kept:+$kept }$r"
		done
		running=$kept
		[ "$(printf '%s' "$running" | wc -w)" -lt "$pool" ] && break
		sleep 2
	done
	(
		case $i in
		09) CARGO_BUILD_JOBS=2 "$REPO_DIR/checks/cpm$i.sh" ;;
		*) "$REPO_DIR/checks/cpm$i.sh" ;;
		esac >"$scratch/$i.out" 2>&1
		printf '%s\n' "$?" >"$scratch/$i.rc"
	) &
	running="${running:+$running }$i"
done
wait
for i in 01 02 03 04 05 06 07 08 09; do
	out=$(cat "$scratch/$i.out" 2>/dev/null || printf 'missing')
	printf 'checks/cpm%s.sh: %s\n' "$i" "$out" >>"$log"
	printf '%s\n' "$out" | grep -q ': PASS' \
		|| fail "checks/cpm$i.sh did not PASS: $out"
done
pass