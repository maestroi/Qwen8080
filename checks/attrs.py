#!/usr/bin/env python3
"""M6a attribute check — two headless screenshots 16 frames apart compared
against the hand-written attribute spec, cell by cell.

Contract: screenshot A is the `--frames 200` picture (frame 200: 200//16 = 12,
even — flashing cells show their normal ink-on-paper), screenshot B is the
`--frames 216` picture (216//16 = 13, odd — flashing cells show ink and paper
swapped; the World of Spectrum 48K reference: "Every 16 frames, the ink and
paper of all flashing bytes is swapped"). The spec (fixtures/mksnap/attr.spec,
written by mksnap.py's attr mode) is the ground truth: one line per 8x8 cell,
`row col ink paper bright flash`. The fixture's glyph in every cell is a known
checkerboard (row byte 0xAA on even rows, 0x55 on odd), so pixel (dx,dy) of a
cell is ink when (dx+dy) is even and paper otherwise; bright picks the brighter
palette entry (bright black is still black).

usage: attrs.py SHOT_A.png SHOT_B.png SPEC  ->  "attrs: OK ..." exit 0,
       or the first mismatches and exit 1 (unreadable image: exit 2).
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import png as pngmod  # the independent reader, same directory

# The Spectrum palette (GOAL: colours 0-7 black, blue, red, magenta, green,
# cyan, yellow, white; bright brighter, bright black still black) — the same
# table the machine draws with and checks/px.py's green probe pins (0 215 0).
NORMAL = [(0, 0, 0), (0, 0, 215), (215, 0, 0), (215, 0, 215),
          (0, 215, 0), (0, 215, 215), (215, 215, 0), (215, 215, 215)]
BRIGHT = [(0, 0, 0), (0, 0, 255), (255, 0, 0), (255, 0, 255),
          (0, 255, 0), (0, 255, 255), (255, 255, 0), (255, 255, 255)]

BORDER = 48  # the screen sits at (48,48) inside the 352x288 picture


def read_spec(path):
    cells = []
    with open(path) as f:
        for line in f:
            line = line.strip()
            if not line or line.startswith("#"):
                continue
            row, col, ink, paper, bright, flash = (int(v) for v in line.split())
            cells.append((row, col, ink, paper, bright, flash))
    if len(cells) != 24 * 32:
        raise ValueError(f"spec has {len(cells)} cells, expected 768")
    return cells


def expected_cell(ink, paper, bright, flash, swapped):
    """The cell's (ink, paper) RGB pair after the flash phase."""
    pal = BRIGHT if bright else NORMAL
    i, p = pal[ink], pal[paper]
    return (p, i) if (flash and swapped) else (i, p)


def check_shot(data, w, h, cells, swapped, label):
    if (w, h) != (352, 288):
        raise ValueError(f"{label}: expected 352x288, got {w}x{h}")
    bad = []
    for row, col, ink, paper, bright, flash in cells:
        ei, ep = expected_cell(ink, paper, bright, flash, swapped)
        for dy in range(8):
            y = BORDER + row * 8 + dy
            for dx in range(8):
                x = BORDER + col * 8 + dx
                off = (y * w + x) * 3
                want = ei if (dx + dy) % 2 == 0 else ep
                got = (data[off], data[off + 1], data[off + 2])
                if got != want:
                    bad.append((label, row, col, dx, dy, want, got))
    return bad


def main():
    if len(sys.argv) != 4:
        print(__doc__.strip().splitlines()[0], file=sys.stderr)
        sys.exit(2)
    shot_a, shot_b, spec = sys.argv[1:4]
    try:
        wa, ha, nch, da = pngmod.decode(shot_a)
        wb, hb, nchb, db = pngmod.decode(shot_b)
        if nch != 3 or nchb != 3:
            raise ValueError("expected RGB screenshots")
        cells = read_spec(spec)
    except Exception as e:
        print(f"attrs.py: {e}", file=sys.stderr)
        sys.exit(2)
    bad = check_shot(da, wa, ha, cells, False, "A(frame 200)")
    bad += check_shot(db, wb, hb, cells, True, "B(frame 216)")
    if bad:
        for label, row, col, dx, dy, want, got in bad[:8]:
            print(f"{label} cell ({row},{col}) px ({dx},{dy}): "
                  f"want {want} got {got}", file=sys.stderr)
        print(f"attrs: FAIL {len(bad)} pixel(s)", file=sys.stderr)
        sys.exit(1)
    print(f"attrs: OK {len(cells)} cells x 2 phases "
          f"(A frame 200 normal, B frame 216 swapped)")


if __name__ == "__main__":
    main()