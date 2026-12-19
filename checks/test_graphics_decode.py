#!/usr/bin/env python3
"""Tests for checks/graphics_decode.py — the decoder's expected values come
from the protocols' own syntax (kitty APC File= control, VT3xx sixel colour
registers and RLE), never from this project's emitters: the test generates
the streams and the reference PNG from its own intent and checks the decoder
agrees (and disagrees when the picture is wrong)."""
import base64
import os
import subprocess
import sys
import tempfile
import unittest
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import graphics_decode  # noqa: E402

W, H = 352, 288


def png_bytes(w, h, rgb):
    """A minimal non-interlaced 8-bit RGB PNG (filter 0, stored deflate)."""
    def chunk(typ, data):
        return (len(data).to_bytes(4, "big") + typ + data
                + zlib.crc32(typ + data).to_bytes(4, "big"))
    ihdr = w.to_bytes(4, "big") + h.to_bytes(4, "big") + bytes([8, 2, 0, 0, 0])
    raw = b"".join(b"\x00" + rgb[y * w * 3:(y + 1) * w * 3] for y in range(h))
    # stored deflate blocks
    blocks = b""
    pos = 0
    while pos < len(raw):
        n = min(65535, len(raw) - pos)
        blocks += bytes([1 if pos + n == len(raw) else 0]) + n.to_bytes(2, "little") \
            + (~n & 0xFFFF).to_bytes(2, "little") + raw[pos:pos + n]
        pos += n
    z = b"\x78\x01" + blocks + zlib.adler32(raw).to_bytes(4, "big")
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", z) + chunk(b"IEND", b"")


def intent_image():
    """The picture both sides must agree on: top half red, bottom white."""
    px = bytearray()
    for y in range(H):
        for x in range(W):
            px += bytes((215, 0, 0) if y < H // 2 else (215, 215, 215))
    return bytes(px)


def sixel_stream(px, w=W, h=H):
    """A colour sixel of `px` written from the VT3xx syntax by hand:
    register 0 black background, register 1 red, register 2 white; per band
    the black plane then one plane per colour, `!N` RLE for runs, `$` CR,
    `-` between bands."""
    regs = [(0, 0, 0), (215, 0, 0), (215, 215, 215)]
    out = bytearray(b"\x1b[H\x1bPq")
    for n, (r, g, b) in enumerate(regs):
        out += f"#{n};2;{r};{g};{b}".encode()
    bands = (h + 5) // 6
    for bnd in range(bands):
        out += b"#0" + b"~" * w + b"$"
        for reg in (1, 2):
            out += f"#{reg}".encode()
            x = 0
            while x < w:
                val = 0
                for y in range(6):
                    py = bnd * 6 + y
                    if py < h:
                        i = (py * w + x) * 3
                        if tuple(px[i:i + 3]) == regs[reg]:
                            val |= 1 << y
                n = 1
                while x + n < w:
                    v2 = 0
                    for y in range(6):
                        py = bnd * 6 + y
                        if py < h:
                            i = (py * w + x + n) * 3
                            if tuple(px[i:i + 3]) == regs[reg]:
                                v2 |= 1 << y
                    if v2 != val:
                        break
                    n += 1
                x += n
                c = b"?" if val == 0 else bytes([63 + val])
                if n >= 4:
                    left = n
                    while left:
                        m = min(255, left)
                        out += f"!{m}".encode() + c
                        left -= m
                else:
                    out += c * n
            out += b"$"
        if bnd + 1 < bands:
            out += b"-"
    out += b"\x1b\\"
    return bytes(out)


def run_decode(capture, headless):
    return graphics_decode.main([capture, headless])


class GraphicsDecodeTests(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp()
        self.px = intent_image()
        self.ref = os.path.join(self.dir, "ref.png")
        with open(self.ref, "wb") as f:
            f.write(png_bytes(W, H, self.px))

    def test_sixel_matches(self):
        cap = os.path.join(self.dir, "cap.txt")
        with open(cap, "wb") as f:
            f.write(b"\x1b[2J\x1b[H" + sixel_stream(self.px) + b"\x1b[?25h")
        self.assertEqual(run_decode(cap, self.ref), 0)

    def test_sixel_mismatch_fails(self):
        bad = bytearray(self.px)
        bad[0] = 0  # one pixel's red -> black
        cap = os.path.join(self.dir, "cap.txt")
        with open(cap, "wb") as f:
            f.write(sixel_stream(bytes(bad)))
        self.assertEqual(run_decode(cap, self.ref), 1)

    def test_kitty_file_transfer_matches(self):
        img = os.path.join(self.dir, "img.png")
        with open(img, "wb") as f:
            f.write(png_bytes(W, H, self.px))
        payload = base64.b64encode(img.encode()).decode()
        cap = os.path.join(self.dir, "cap.txt")
        with open(cap, "wb") as f:
            f.write(f"\x1b_Ga=T,i=1,q=2,f=100,t=f,s={W},v={H},c=80,r=24;{payload}\x1b\\".encode())
        self.assertEqual(run_decode(cap, self.ref), 0)

    def test_kitty_wrong_picture_fails(self):
        other = bytearray(self.px)
        other[-3:] = bytes((0, 0, 0))
        img = os.path.join(self.dir, "img.png")
        with open(img, "wb") as f:
            f.write(png_bytes(W, H, bytes(other)))
        payload = base64.b64encode(img.encode()).decode()
        cap = os.path.join(self.dir, "cap.txt")
        with open(cap, "wb") as f:
            f.write(f"\x1b_Ga=T,f=100,t=f,s={W},v={H};{payload}\x1b\\".encode())
        self.assertEqual(run_decode(cap, self.ref), 1)

    def test_no_graphics_fails(self):
        cap = os.path.join(self.dir, "cap.txt")
        with open(cap, "wb") as f:
            f.write(b"\x1b[2J\x1b[Hsome text\x1b[0m")
        self.assertEqual(run_decode(cap, self.ref), 1)


if __name__ == "__main__":
    unittest.main()