#!/usr/bin/env python3
"""One-pixel RGB reader for headless-screenshot checks (stdlib only).

Reads the RGB of a single pixel through checks/png.py — the independent
reader — and prints it as "R G B". Used by the spectrum gates to pin border
and paper colours (sp01) and snapshot runs (M5a's green probe).

usage: px.py SCREENSHOT.png X Y  ->  "R G B", exit 0
       (exit 2 on unreadable image, out-of-range coordinate or bad usage)
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import png as pngmod  # the independent reader, same directory


def main():
    if len(sys.argv) != 4:
        print(__doc__.strip().splitlines()[0], file=sys.stderr)
        sys.exit(2)
    path, xs, ys = sys.argv[1], sys.argv[2], sys.argv[3]
    try:
        x, y = int(xs), int(ys)
        w, h, nch, data = pngmod.decode(path)
        if nch != 3:
            raise ValueError(f"expected RGB, got {nch} channel(s)")
    except Exception as e:  # unreadable/invalid input is an error, not a crash
        print(f"px.py: {e}", file=sys.stderr)
        sys.exit(2)
    if not (0 <= x < w and 0 <= y < h):
        print(f"px.py: ({x},{y}) outside {w}x{h}", file=sys.stderr)
        sys.exit(2)
    stride = w * 3
    off = y * stride + x * 3
    print(data[off], data[off + 1], data[off + 2])


if __name__ == "__main__":
    main()
