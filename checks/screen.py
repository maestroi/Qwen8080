#!/usr/bin/env python3
"""Crop the 256x192 screen region out of a Spectrum picture, for the
reference-compare checks (M4a: Castaway's loading screen vs the author's
loading.png).

usage: screen.py SHOT OUT              our headless screenshot (352x288, 48px
                                      border): crop the 256x192 screen out.
       screen.py REF IN OUT            the author's reference picture
                                      (800x600): crop its screen region
                                      (80,60)-(720,540) and downscale 2.5x
                                      (nearest) to 256x192.

The screen region of the reference is the black picture area inside the
author's striped border; the crop box is pinned by the image's own geometry
(stripe colours outside, picture inside). Reads with the independent
png.py reader; writes a plain 8-bit RGB PNG (zlib stdlib).
"""
import os
import struct
import sys
import zlib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import png  # the repo's independent PNG reader


def crop_shot(path, out):
    w, h, nch, data = png.decode(path)
    if (w, h) != (352, 288):
        print(f"ERROR: {path} is {w}x{h}, not the 352x288 bordered shot")
        return 2
    write(out, 256, 192,
          bytes(b for y in range(48, 240) for x in range(48, 304)
                for b in data[(y * w + x) * nch:(y * w + x) * nch + 3]))
    return 0


def crop_ref(path, out):
    w, h, nch, data = png.decode(path)
    if (w, h) != (800, 600):
        print(f"ERROR: {path} is {w}x{h}, not the 800x600 reference")
        return 2
    x0, y0, sw, sh = 80, 60, 640, 480  # 2.5x the 256x192 screen
    rows = []
    for y in range(192):
        line = bytearray()
        for x in range(256):
            sx, sy = x0 + int(x * 2.5), y0 + int(y * 2.5)
            line += data[(sy * w + sx) * nch:(sy * w + sx) * nch + 3]
        rows.append(bytes(line))
    write(out, 256, 192, b"".join(rows))
    return 0


def write(path, w, h, rgb):
    def chunk(typ, payload):
        c = struct.pack(">I", len(payload)) + typ + payload
        return c + struct.pack(">I", zlib.crc32(typ + payload) & 0xFFFFFFFF)
    ihdr = struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)
    raw = b"".join(b"\x00" + rgb[r * w * 3:(r + 1) * w * 3] for r in range(h))
    data = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) \
        + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b"")
    with open(path, "wb") as f:
        f.write(data)


def main():
    if len(sys.argv) < 3:
        print(__doc__)
        return 2
    ref = sys.argv[1] == "REF"
    i = 2 if ref else 1
    return crop_ref(sys.argv[i], sys.argv[i + 1]) if ref \
        else crop_shot(sys.argv[i], sys.argv[i + 1])


if __name__ == "__main__":
    sys.exit(main())