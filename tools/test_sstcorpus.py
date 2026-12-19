#!/usr/bin/env python3
"""Tests for tools/sstcorpus.py — the sst corpus rule-mining tool.

Ground truth:
- the synthetic case below is built from the corpus's own documented shape
  (initial/final/ram sorted-by-address) and the RETN rule the Z80 documents
  (pop PC little-endian, SP+=2, IFF1<-IFF2, nothing else touched);
- the live corpus check (`ed 55` agrees with the RETN rule with 0 violations,
  1000 cases) is the QA-verified answer PLAN.md's tool item pins.

Run: python3 tools/test_sstcorpus.py  (stdlib unittest; needs python3 only)
"""
import json
import subprocess
import sys
import unittest
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
sys.path.insert(0, str(TOOLS))

CORPUS = Path.home() / ".cache/openloop/sst/z80/ed 55.json"
ADAPTER = TOOLS.parent / "target/release/examples/sst_adapter"

try:
    import sstcorpus  # noqa: E402
except ImportError:
    sstcorpus = None


def synth_case():
    """One RETN case in corpus shape: SP=0x2000 holds 0x5678 little-endian."""
    ram = [[0x2000, 0x78], [0x2001, 0x56], [0x8000, 0xED], [0x8001, 0x55]]
    init = {"pc": 0x8000, "sp": 0x2000, "a": 0x11, "f": 0x02, "b": 0x22,
            "c": 0x33, "d": 0x44, "e": 0x55, "h": 0x66, "l": 0x77,
            "ix": 0x9999, "iy": 0xAAAA, "af_": 0x8989, "bc_": 0xB0B0,
            "de_": 0xC0C0, "hl_": 0xD0D0, "iff1": 1, "iff2": 0, "im": 0,
            "ram": ram}
    final = dict(init)
    final.pop("ram")
    final.update({"pc": 0x5678, "sp": 0x2002, "iff1": 0, "iff2": 0,
                  "ram": ram})
    return {"name": "SYNTH 0000", "initial": init, "final": final}


class RuleModel(unittest.TestCase):
    def test_retn_rule_on_synthetic_case(self):
        case = synth_case()
        violations, skipped = sstcorpus.rule_violations([case], "retn")
        self.assertEqual(violations, [])
        self.assertEqual(skipped, 0)

    def test_unreadable_case_is_skipped_not_agreed(self):
        # A case whose ram does not cover the stack top cannot be judged:
        # it must be counted as skipped, never as silent agreement.
        case = synth_case()
        case["initial"]["ram"] = [[0x2000, 0x78]]  # hi byte missing
        case["final"]["ram"] = case["initial"]["ram"]
        violations, skipped = sstcorpus.rule_violations([case], "retn")
        self.assertEqual(violations, [])
        self.assertEqual(skipped, 1)

    def test_wrong_golden_detected(self):
        # A golden with the wrong PC (as a wrong parse would produce) must
        # be reported as exactly one violation naming the pc field.
        case = synth_case()
        case["final"]["pc"] = 0x5679
        violations, _ = sstcorpus.rule_violations([case], "retn")
        self.assertEqual(len(violations), 1)
        self.assertIn("pc", violations[0][1])

    def test_wrong_sp_rule_detected(self):
        # SP+=3 instead of +2 must not silently agree.
        case = synth_case()
        case["final"]["sp"] = 0x2003
        violations, _ = sstcorpus.rule_violations([case], "retn")
        self.assertEqual(len(violations), 1)
        self.assertIn("sp", violations[0][1])

    def test_iff1_copied_from_iff2(self):
        case = synth_case()
        case["final"]["iff1"] = 1  # wrong: RETN copies IFF2 (0) into IFF1
        violations, _ = sstcorpus.rule_violations([case], "retn")
        self.assertEqual(len(violations), 1)
        self.assertIn("iff1", violations[0][1])


class CliRule(unittest.TestCase):
    @unittest.skipUnless(CORPUS.is_file(), "sst corpus not cached")
    def test_ed55_retn_zero_violations(self):
        # The QA-verified answer the plan item pins: 1000 cases, 0 violations.
        out = subprocess.run(
            [sys.executable, str(TOOLS / "sstcorpus.py"), "ed 55",
             "--rule", "retn"],
            capture_output=True, text=True, timeout=120)
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertIn("0 violations", out.stdout)
        self.assertIn("1000", out.stdout)

    def test_unknown_rule_fails(self):
        out = subprocess.run(
            [sys.executable, str(TOOLS / "sstcorpus.py"), "ed 55",
             "--rule", "no-such-rule"],
            capture_output=True, text=True, timeout=60)
        self.assertNotEqual(out.returncode, 0)


@unittest.skipUnless(CORPUS.is_file() and ADAPTER.is_file(),
                     "sst corpus or adapter binary not present")
class CliAdapter(unittest.TestCase):
    def test_ed55_adapter_agrees(self):
        out = subprocess.run(
            [sys.executable, str(TOOLS / "sstcorpus.py"), "ed 55",
             "--adapter", str(ADAPTER)],
            capture_output=True, text=True, timeout=600)
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertIn("0 mismatches", out.stdout)


if __name__ == "__main__":
    unittest.main()