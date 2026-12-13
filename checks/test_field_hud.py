#!/usr/bin/env python3
"""Tests for checks/field_hud.py — the real-speed decoder over tmux captures.

Ground truth: the real product's real captures. In a tmux 114x66 pane of
`i8080 play games/invaders.bin`, the no-key attract screen's lowest content
is STARTMSG (ends at terminal row 49) and the bottom game rows 50-64 — the
ship band — are BLANK (verified on a real attract capture), while the
playing field keeps the ship in that band (game rows 55-56 render at rows
56-57; a GAMEOVER freeze keeps an explosion block there too). So the
decoder must:
  * PASS on two real field captures taken ~1 s apart (band non-blank,
    captures differ) — the item's check timing: C, 1, sleep 3, capture,
    sleep 1, capture;
  * FAIL on a real attract capture (band blank — the blur case);
  * FAIL on two identical captures (frozen picture — the slideshow case);
  * FAIL on a deliberately-wrong field capture with the band blanked out.

The idle game can end as early as ~2.9 s (the bomb LCG is seeded from the
title blink counter), so the check timing can occasionally land both
captures on the same phase of the GAMEOVER blink — which the decoder
(correctly) reports as identical. The field-pair capture retries that one
known flake, up to 3 runs.

Run: python3 checks/test_field_hud.py  (stdlib unittest; needs tmux and the
release binary, exactly like the item's own check)
"""
import subprocess
import sys
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
HUD = REPO / "checks" / "field_hud.py"
BIN = REPO / "target" / "release" / "i8080"
GAME = "games/invaders.bin"
BLANK = "\u2800"
BAND_FIRST, BAND_LAST = 50, 64  # terminal rows (0-based) of the ship band
TMP = Path("/tmp/opencode")


def tmux_run(session, steps):
    """One tmux session: launch the game, then run the paced steps in order.
    A step 'CAP:<path>' captures the pane to <path>; '{S}' is the session."""
    seq = (
        f"tmux kill-session -t {session} 2>/dev/null; "
        f"tmux new-session -d -s {session} -x 114 -y 66 '{BIN}' play {GAME}; "
    )
    for st in steps:
        if st.startswith("CAP:"):
            seq += f"tmux capture-pane -p -t {session} > {st[4:]}; "
        else:
            seq += st.replace("{S}", session) + "; "
    seq += f"tmux kill-session -t {session}"
    subprocess.run(["sh", "-c", seq], check=True, capture_output=True)


def run_hud(cap1, cap2):
    return subprocess.run(
        [sys.executable, str(HUD), cap1, cap2],
        capture_output=True, text=True,
    )


class FieldHud(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        TMP.mkdir(parents=True, exist_ok=True)
        cls.f1 = TMP / "fieldhud-test-f1.txt"
        cls.f2 = TMP / "fieldhud-test-f2.txt"
        cls.at = TMP / "fieldhud-test-attract.txt"
        tmux_run("fhT-attract", ["sleep 1.5", f"CAP:{cls.at}"])
        cls.attract = cls.at.read_text(encoding="utf-8")
        cls.field = cls.capture_field_pair()

    @classmethod
    def capture_field_pair(cls):
        """The item's check timing, captures interleaved with the sleeps;
        retry the known GAMEOVER same-phase identical flake (up to 3 runs).
        Any other outcome is returned as-is for the tests to judge."""
        for _ in range(3):
            tmux_run("fhT-field", [
                "sleep 1", "tmux send-keys -t {S} c", "sleep 0.3",
                "tmux send-keys -t {S} 1", "sleep 3", f"CAP:{cls.f1}",
                "sleep 1", f"CAP:{cls.f2}",
            ])
            r = run_hud(str(cls.f1), str(cls.f2))
            if r.returncode == 0 or "identical" not in r.stdout:
                return [cls.f1.read_text(encoding="utf-8"),
                        cls.f2.read_text(encoding="utf-8")]
        return [cls.f1.read_text(encoding="utf-8"),
                cls.f2.read_text(encoding="utf-8")]

    def test_field_captures_pass(self):
        r = run_hud(str(self.f1), str(self.f2))
        self.assertEqual(r.returncode, 0, r.stderr + r.stdout)
        self.assertIn("PASS", r.stdout)

    def test_attract_capture_fails(self):
        # Verified against the REAL attract capture: the band is blank there,
        # so the decoder must refuse it (a blur that is already on attract).
        r = run_hud(str(self.at), str(self.at))
        self.assertNotEqual(r.returncode, 0)
        self.assertNotIn("PASS", r.stdout)

    def test_identical_captures_fail(self):
        # Same real field capture twice: band non-blank, but frozen (a
        # slideshow) — the differ clause must catch it.
        r = run_hud(str(self.f1), str(self.f1))
        self.assertNotEqual(r.returncode, 0)
        self.assertNotIn("PASS", r.stdout)

    def test_blanked_band_capture_fails(self):
        # Deliberately wrong input: the real field capture with the ship
        # band (rows 50-64) blanked out — the non-blank clause must fail.
        lines = self.field[0].splitlines()
        for i in range(BAND_FIRST, BAND_LAST + 1):
            lines[i] = BLANK * 114
        wrong = TMP / "fieldhud-test-blanked.txt"
        wrong.write_text("\n".join(lines) + "\n", encoding="utf-8")
        r = run_hud(str(wrong), str(self.f2))
        self.assertNotEqual(r.returncode, 0)
        self.assertNotIn("PASS", r.stdout)


if __name__ == "__main__":
    unittest.main()
