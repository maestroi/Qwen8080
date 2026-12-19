#!/usr/bin/env python3
"""Frame-to-text readback for headless-screenshot checks (stdlib only).

Reads a 352x288 screenshot (256x192 screen inside a 48px border) and prints
the 24 lines of 32 characters the screen shows. The character shapes come
from the committed ROM's own character set (roms/48.rom, codes 0x20-0x7F at
0x3D00) — ground truth, never this project's code; the pixels come from
checks/png.py, the independent reader. A cell whose pixels match no glyph
reads '?'.

usage: text.py SCREENSHOT.png  -> 24 lines, exit 0 (or 2 if unreadable)
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import png as pngmod  # the independent reader, same directory

BORDER = 48
W, H = 256, 192  # the screen inside the border
COLS, ROWS = W // 8, H // 8  # 32 x 24 character cells


def load_charset():
    """The ROM's character set: code -> 8 row bytes (bit 7 = leftmost pixel)."""
    rom_path = os.path.join(
        os.path.dirname(os.path.abspath(__file__)), "..", "roms", "48.rom"
    )
    with open(rom_path, "rb") as f:
        rom = f.read()
    glyphs = {}
    for code in range(0x20, 0x80):
        base = 0x3D00 + (code - 0x20) * 8
        glyphs[code] = tuple(rom[base + i] for i in range(8))
    return glyphs


def read_cell(grid, cx, cy):
    """The 8x8 pixel colours of character cell (cx, cy) as rows of tuples."""
    return tuple(
        tuple(grid[cy * 8 + dy][cx * 8 + dx] for dx in range(8))
        for dy in range(8)
    )


def glyph_pixels(code, glyphs, ink, paper):
    rows = glyphs[code]
    return tuple(
        tuple(ink if (rows[y] >> (7 - x)) & 1 else paper for x in range(8))
        for y in range(8)
    )


def decode_cell(cell, glyphs):
    """One cell's colours -> the character code they show (0x20-0x7F) or '?'."""
    colours = {}
    for row in cell:
        for px in row:
            colours[px] = colours.get(px, 0) + 1
    if len(colours) <= 1:
        return 0x20  # a uniform cell is blank
    ranked = sorted(colours, key=lambda c: (-colours[c], c))
    paper = ranked[0]
    # The ink is the most common other colour; if several remain, try the
    # pairs that match a glyph exactly.
    inks = ranked[1:]
    for code in range(0x20, 0x80):
        if glyph_pixels(code, glyphs, inks[0], paper) == cell:
            return code
    for ink in inks:
        for code in range(0x20, 0x80):
            if glyph_pixels(code, glyphs, ink, paper) == cell:
                return code
    return ord("?")


def shown_char(code):
    """The character a decoded code shows: the ROM charset's 0x7F slot holds
    the copyright symbol (the glyph at 0x3FF8 — the boot string's first
    printed character), not DEL, so a faithful readback reports ©."""
    return chr(0xA9) if code == 0x7F else chr(code)


def main():
    if len(sys.argv) != 2:
        print(__doc__)
        sys.exit(2)
    try:
        w, h, nch, data = pngmod.decode(sys.argv[1])
    except Exception as e:
        print(f"text.py: cannot read {sys.argv[1]}: {e}", file=sys.stderr)
        sys.exit(2)
    if w != W + 2 * BORDER or h != H + 2 * BORDER or nch != 3:
        print(
            f"text.py: expected {W + 2 * BORDER}x{H + 2 * BORDER} RGB, "
            f"got {w}x{h} (channels {nch})",
            file=sys.stderr,
        )
        sys.exit(2)
    stride = w * 3
    grid = [
        [
            tuple(data[r * stride + c * 3: r * stride + c * 3 + 3])
            for c in range(BORDER, BORDER + W)
        ]
        for r in range(BORDER, BORDER + H)
    ]
    glyphs = load_charset()
    for cy in range(ROWS):
        line = "".join(
            shown_char(decode_cell(read_cell(grid, cx, cy), glyphs))
            for cx in range(COLS)
        )
        print(line.rstrip())


if __name__ == "__main__":
    main()
