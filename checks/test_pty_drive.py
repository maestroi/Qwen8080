#!/usr/bin/env python3
"""Tests for checks/pty_drive.py — the capture path must work when its parent
directory does not exist.

Ground truth: the script's own documented contract (exit 0 = the child exited
with status 0; CAPTURE holds the child's raw output). GitHub CI runners have
no /tmp/opencode (that directory is this loop's local scratch area), and four
pty-based integration tests (list_help, m10_list, m10_list_return,
terminal_fit) hand pty_drive.py capture paths under it. On the old code the
bare open(CAPTURE, "wb") raises FileNotFoundError -> traceback, exit 1, and
those tests panic ("the pty session ended badly") — the CI failure this test
pins. On fixed code the parent directory is created and the drive works.

Run: python3 checks/test_pty_drive.py  (stdlib unittest; needs python3 only)
"""
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

DRIVER = str(Path(__file__).with_name("pty_drive.py"))


def drive(cap: Path, cmd: str, timeout: int = 10):
    return subprocess.run(
        [sys.executable, DRIVER, str(cap), str(timeout), "--", "sh", "-c", cmd],
        input=b"",
        capture_output=True,
        timeout=60,
    )


class CaptureParentDir(unittest.TestCase):
    def test_missing_parent_dir_is_created_and_capture_holds_output(self):
        with tempfile.TemporaryDirectory() as tmp:
            cap = Path(tmp) / "no" / "such" / "dir" / "capture.bin"
            self.assertFalse(cap.parent.exists(), "precondition: parent missing")
            proc = drive(cap, "printf hello")
            self.assertEqual(
                proc.returncode, 0, f"driver must exit 0: {proc.stderr.decode()}"
            )
            self.assertEqual(proc.stderr, b"", f"no traceback: {proc.stderr!r}")
            self.assertTrue(cap.is_file(), "capture file must exist")
            self.assertIn(b"hello", cap.read_bytes(), "capture holds child output")

    def test_existing_dir_and_bare_name_still_work(self):
        with tempfile.TemporaryDirectory() as tmp:
            cap = Path(tmp) / "capture.bin"
            proc = drive(cap, "printf world")
            self.assertEqual(proc.returncode, 0, proc.stderr.decode())
            self.assertIn(b"world", cap.read_bytes())


if __name__ == "__main__":
    unittest.main(verbosity=2)
