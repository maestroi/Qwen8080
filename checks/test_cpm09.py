#!/usr/bin/env python3
"""Tests for checks/cpm09.sh — the release-tag gate's collect-all defect
naming, the release-tag area's "Done means" requirement.

Ground truth: the gate's own clause set, exercised on deliberately-wrong
fixture repos through the Z_REPO probe hook in lib.sh (Z_FIXTURES
precedent) — never on the real repo's state, and no git tag is ever
created/moved/pushed here (LESSONS: never push a tag; a session-placed
v0.4.0 squats OpenLoop's merge-time name). The tests pin:
  * a fixture with five planted defects (version 0.4.1 with no matching
    CHANGELOG section and no tag, README missing Backspace + Ctrl-],
    ci.yml missing CPUTEST) names EVERY one of them in ONE run (rc 1) —
    the collect-all rework, so "fix only the defects it names" needs no
    hand extraction in the red state;
  * a one-voice-correct fixture (Cargo.toml 0.4.0 == CHANGELOG
    `## [0.4.0]` == tag v0.4.0, complete README/ci/release) names no
    version/README/CI defect at all — only the fixture's missing Rust
    source ("release build failed"), the fixture never fetching or booting;
  * the pre-merge shape (Cargo 0.4.0 == CHANGELOG `## [0.4.0]`, an older
    tag v0.3.0 exists, no v0.4.0) names exactly the tag pin and nothing
    else — DIRECTION: "the gate's only red clause is the tag pin";
  * running the gate on a tag-less fixture leaves the fixture's refs
    untouched — the gate reads tag state only, never creates it (the
    session never creates/moves/pushes tag state either; LESSONS: a
    session-placed v0.4.0 squats OpenLoop's merge-time name).

Run: python3 checks/test_cpm09.py  (stdlib unittest; no network)
"""
import os
import re
import subprocess
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
GATE = REPO / "checks" / "cpm09.sh"
FAIL_LINE = re.compile(r"^cpm09: FAIL: (.*)$", re.M)

README_OK = """# Fixture
mkdisk cpm.img
boot cpm.img
Ctrl-C quits
Backspace deletes
Ctrl-] exits
disk put
"""

CI_OK = """name: ci
jobs:
  t:
    steps:
      - run: cargo fmt --check && cargo clippy
      - run: TST8080.COM 8080EXM.COM CPUTEST.COM 8080PRE.COM
      - run: mkdisk fixtures/cpm.img && boot cpm.img
"""

REL_OK = """name: release
jobs:
  linux-x86_64:
    runs-on: ubuntu-latest
"""


def make_repo(root: Path, version: str, changelog: str, readme: str,
              ci: str, rel: str, tag) -> None:
    (root / ".github" / "workflows").mkdir(parents=True)
    (root / "Cargo.toml").write_text(
        '[package]\nname = "cpm09-fixture"\nversion = "%s"\n' % version)
    (root / "CHANGELOG.md").write_text(changelog)
    (root / "README.md").write_text(readme)
    (root / ".github" / "workflows" / "ci.yml").write_text(ci)
    (root / ".github" / "workflows" / "release.yml").write_text(rel)
    verify = root / "verify.sh"
    verify.write_text("#!/bin/sh\nexit 0\n")
    verify.chmod(0o755)
    git = ["git", "-C", str(root)]
    for args in (["init", "-q"], ["config", "user.email", "fixture@local"],
                 ["config", "user.name", "fixture"], ["add", "-A"],
                 ["commit", "-qm", "fixture"]):
        subprocess.run(git + args, check=True, capture_output=True)
    if tag:
        subprocess.run(git + ["tag", tag], check=True, capture_output=True)


def run_gate(root: Path) -> subprocess.CompletedProcess:
    env = dict(os.environ, Z_REPO=str(root))
    return subprocess.run(["sh", str(GATE)], env=env,
                          capture_output=True, text=True, timeout=600)


class Cpm09GateTest(unittest.TestCase):
    def test_names_every_planted_defect_in_one_run(self):
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            make_repo(
                root, "0.4.1",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK.replace("Backspace deletes\n", "")
                         .replace("Ctrl-] exits\n", ""),
                CI_OK.replace(" CPUTEST.COM", ""),
                REL_OK, None)
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "CHANGELOG has no section for 0.4.1",
                "no tag v0.4.1",
                "README key map has no Backspace",
                "README key map has no Ctrl-]",
                "ci.yml does not run CPUTEST",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)
            self.assertNotIn("no tag v0.4.0", named)

    def test_one_voice_correct_fixture_names_no_clause_defect(self):
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_OK, REL_OK, "v0.4.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {"release build failed"}, out.stdout)

    def test_pre_merge_shape_names_exactly_the_tag_pin(self):
        # The real repo's shape until OpenLoop's release merge places
        # v0.4.0: Cargo 0.4.0 == CHANGELOG `## [0.4.0]`, an older tag
        # (v0.3.0) exists, no v0.4.0. The gate's only clause defect must
        # be the tag pin (plus the fixture's own missing Rust source) —
        # DIRECTION: the gate's only red clause is the tag pin, and it
        # stays red by design; no other clause may fire in this state.
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_OK, REL_OK, "v0.3.0")
            out = run_gate(root)
            named = set(FAIL_LINE.findall(out.stdout))
            self.assertEqual(out.returncode, 1)
            self.assertEqual(named, {
                "no tag v0.4.0",
                "release build failed",  # the fixture has no Rust source
            }, out.stdout)

    def test_gate_creates_no_tag_state(self):
        # LESSONS: never push a tag; a session-placed v0.4.0 squats the
        # merge-time name and is reverted. The gate must read tag state
        # only: running it on a tag-less fixture leaves that repo's refs
        # untouched (no tag appears, no tag is moved).
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as td:
            root = Path(td) / "repo"
            root.mkdir()
            make_repo(
                root, "0.4.0",
                "# Changelog\n\n## [0.4.0] - 2026-12-16\n\n- one\n",
                README_OK, CI_OK, REL_OK, None)
            git = ["git", "-C", str(root)]
            before = subprocess.run(git + ["tag", "-l"], capture_output=True,
                                    text=True, check=True).stdout
            self.assertEqual(before, "")
            run_gate(root)
            after = subprocess.run(git + ["tag", "-l"], capture_output=True,
                                   text=True, check=True).stdout
            self.assertEqual(after, "")


if __name__ == "__main__":
    unittest.main(verbosity=2)
