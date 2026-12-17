#!/usr/bin/env python3
"""Tests for checks/px.py — the one-pixel RGB reader the spectrum gates use
(border/paper colour pins, M5a's green probe).

Ground truth: the synthetic PNGs this test writes itself with known RGB
values (a minimal stdlib writer — zlib + struct, filter 0), read back through
png.py's independent decoder. The values are the test's own intent, not any
emulator output.

Run: python3 checks/test_px.py  (stdlib unittest; needs python3 only)
"""
import struct
import subprocess
import sys
import tempfile
import unittest
import zlib
from pathlib import Path

PX = str(Path(__file__).with_name("px.py"))


def write_png(path: Path, pixels):
    """Write a non-interlaced 8-bit RGB PNG (filter 0) from rows of
    (r, g, b) tuples — the test's own known-value fixture."""
    h = len(pixels)
    w = len(pixels[0])
    raw = b"".join(
        b"\x00" + bytes(c for px in row for c in px) for row in pixels
    )

    def chunk(typ, data):
        return (
            struct.pack(">I", len(data))
            + typ
            + data
            + struct.pack(">I", zlib.crc32(typ + data) & 0xFFFFFFFF)
        )

    ihdr = struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)
    png = (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", zlib.compress(raw))
        + chunk(b"IEND", b"")
    )
    path.write_bytes(png)


def read_px(path: Path, x: int, y: int):
    return subprocess.run(
        [sys.executable, PX, str(path), str(x), str(y)],
        capture_output=True,
        text=True,
    )


class PxReadsKnownValues(unittest.TestCase):
    def test_reads_the_exact_rgb_at_each_coordinate(self):
        with tempfile.TemporaryDirectory() as tmp:
            png = Path(tmp) / "known.png"
            write_png(
                png,
                [
                    [(10, 20, 30), (40, 50, 60), (70, 80, 90)],
                    [(90, 80, 70), (0, 215, 0), (215, 215, 215)],
                ],
            )
            self.assertEqual(read_px(png, 0, 0).stdout.strip(), "10 20 30")
            self.assertEqual(read_px(png, 1, 0).stdout.strip(), "40 50 60")
            self.assertEqual(read_px(png, 2, 0).stdout.strip(), "70 80 90")
            self.assertEqual(read_px(png, 0, 1).stdout.strip(), "90 80 70")
            self.assertEqual(read_px(png, 1, 1).stdout.strip(), "0 215 0")
            self.assertEqual(read_px(png, 2, 1).stdout.strip(), "215 215 215")
            for r in (read_px(png, x, y) for x, y in ((0, 0), (1, 1), (2, 0))):
                self.assertEqual(r.returncode, 0)

    def test_out_of_range_coordinate_is_an_error_not_a_crash(self):
        with tempfile.TemporaryDirectory() as tmp:
            png = Path(tmp) / "known.png"
            write_png(png, [[(1, 2, 3), (4, 5, 6)], [(7, 8, 9), (10, 11, 12)]])
            for x, y in ((2, 0), (0, 2), (-1, 0), (0, -1)):
                r = read_px(png, x, y)
                self.assertEqual(r.returncode, 2, f"({x},{y})")
                self.assertNotIn("Traceback", r.stderr)

    def test_unreadable_file_is_an_error_not_a_crash(self):
        with tempfile.TemporaryDirectory() as tmp:
            bad = Path(tmp) / "notpng.bin"
            bad.write_bytes(b"definitely not a png")
            r = read_px(bad, 0, 0)
            self.assertEqual(r.returncode, 2)
            self.assertNotIn("Traceback", r.stderr)
            missing = read_px(Path(tmp) / "nope.png", 0, 0)
            self.assertEqual(missing.returncode, 2)
            self.assertNotIn("Traceback", missing.stderr)


if __name__ == "__main__":
    unittest.main()
