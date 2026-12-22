#!/usr/bin/env python3
"""Structural tests for checks/sp07.sh clause 8.

The clause-8 gates share three contention sources: the fetch_* caches in
fixtures/ (destructive rm -rf / shared .part), cargo's shared target-dir
lock, and evidence files (sw01 re-runs cpm01-cpm08, so their evidence
collides with the top-level gates). The rework must therefore pre-fill and
validate the caches serially with no swallowed failures, give every gate a
private worktree (private git-dir, hence private evidence), a private
CARGO_TARGET_DIR and a private fixtures copy, and still run a bounded pool
that waits for every gate and checks rc == 0 and ': PASS' per gate, in
original order. These tests pin that structure; they fail on the old
pool-of-4 script (no isolation, `|| true` pre-fill, shared target).
"""
import pathlib
import unittest

SP07 = pathlib.Path(__file__).with_name("sp07.sh").read_text()

GATES = (
    "sw01 sw02 sw03 sw04 sw05 sw06 sw07 "
    "cpm01 cpm02 cpm03 cpm04 cpm05 cpm06 cpm07 cpm08 "
    "m01 m02 m03 m04 m05 m06 m07 m08-fixed m09 m10 m11 m12 m13 "
    "z01 z02 z03 z04 z05 z06 z07 z08"
).split()


class Sp07Clause8(unittest.TestCase):
    def test_top_ensure_release_first(self):
        self.assertIn('bin=$(ensure_release)', SP07)
        self.assertLess(SP07.index("ensure_release"), SP07.index("# 8."))

    def test_every_gate_listed(self):
        for gate in GATES:
            self.assertIn(gate, SP07, f"gate {gate} missing from sp07.sh")

    def test_fetch_prefill_is_strict_not_swallowed(self):
        # Pre-fill must not hide failures behind `|| true`.
        for line in SP07.splitlines():
            stripped = line.strip()
            if stripped.startswith("fetch_"):
                self.assertNotIn("|| true", stripped, line)
        # Validation after pre-fill: every cache must be checked present.
        self.assertIn("prefill_ok", SP07)
        self.assertIn('.fetched', SP07)

    def test_prefill_runs_before_any_gate_launch(self):
        self.assertLess(SP07.index("prefill_ok"), SP07.index("launch()"))

    def test_per_gate_isolation(self):
        self.assertIn("worktree add", SP07)
        self.assertIn("CARGO_TARGET_DIR=", SP07)
        self.assertIn("Z_FIXTURES=", SP07)
        self.assertIn("cp -al", SP07)

    def test_bounded_pool_reaps_and_waits_for_all(self):
        self.assertIn("pool=", SP07)
        # Prune by .rc completion, not by waiting for the oldest PID:
        # the oldest gate (sw01) is the longest, so wait-oldest blocked
        # the launch loop while finished slots sat idle.
        self.assertIn("prune()", SP07)
        self.assertNotIn('wait "$oldest"', SP07)
        # A bare `wait` after the launch loop reaps every launched gate.
        self.assertIn("\nwait\n", SP07)

    def test_per_gate_rc_and_pass_grep_in_order(self):
        self.assertTrue('[ "$rc" = 0 ]' in SP07 or '[ "$rc" != 0 ]' in SP07)
        self.assertIn("grep -q ': PASS'", SP07)
        self.assertIn('>>"$log"', SP07)
        # Report walks the original $gates order (harvested cpm01-cpm08
        # checked against sw01's fresh evidence, the rest against .rc).
        self.assertIn("for g in $gates; do", SP07)
        self.assertIn("harvested from sw01", SP07)

    def test_isolation_prepared_before_launching(self):
        # Copies/worktrees are made before any gate runs, so a gate's
        # cargo writes never race a later `cp -al` of the shared target.
        self.assertLess(SP07.index("prepare_worktree()"), SP07.index("launch()"))
        self.assertLess(SP07.index("prepare_fixtures()"), SP07.index("launch()"))

    def test_pre_warm_builds_test_binaries(self):
        # ./verify.sh is ~190s warm, mostly test execution; a gate
        # whose target copy must still compile the test suite pays
        # that build again. The pre-warm must build them first.
        prewarm = SP07[SP07.index("cargo fmt"):SP07.index("fetch_fixture BBCBASIC")]
        self.assertIn("cargo test --workspace --no-run", prewarm)

    def test_worktree_sources_backdated(self):
        # A fresh checkout stamps sources newer than the pre-warm
        # artifacts, so cargo in the gate would rebuild everything.
        self.assertIn("touch -h -d @946684800", SP07)

    def test_pool_is_cpu_count_not_oversubscribed(self):
        self.assertIn("pool=$(nproc", SP07)
        self.assertNotIn("pool=6", SP07)

    def test_per_gate_tmpdir(self):
        # Gates honour TMPDIR for scratch; a shared /tmp would let
        # concurrent gates' tests collide on fixed temp paths.
        self.assertIn('TMPDIR="$gatedir/tmp-$1"', SP07)

    def test_longest_first_launch_but_original_order_report(self):
        launch = SP07[SP07.index("launch_order="):SP07.index("launch()")]
        self.assertTrue(launch.index("sw01") < launch.index("sw02"))
        self.assertTrue(launch.index("m01") < launch.index("sw02"))
        # cpm01-cpm08 and z05 are not top-level launches: cpm gates are
        # harvested from sw01's nested run, z05 is deferred (below).
        self.assertNotIn("cpm01", launch)
        self.assertNotIn("z05", launch)
        # z07 is launched ahead of the main loop, before the
        # pre-build wait, so its headless runs overlap the pre-builds.
        self.assertLess(SP07.index("\nlaunch z07"), SP07.index("for g in $launch_order"))
        # The report loop still walks the original $gates order.
        self.assertIn("for g in $gates; do", SP07)

    def test_z05_deferred_until_first_heavy_drains(self):
        # Waiting for all three heavies serialized z05 behind the
        # longest (641s total, all gates green); the trigger is any
        # one heavy .rc, leaving at most two heavies alongside z05.
        defer = SP07[SP07.index("Defer z05 until the FIRST heavy"):SP07.index("launch z05")]
        self.assertIn("heavy_done", defer)
        self.assertIn("sw01 m01 z07", defer)


if __name__ == "__main__":
    unittest.main()
