#!/usr/bin/env python3
"""Assert the game's braille title READS "SPACE INVADERS" in a pty capture.

usage: title_hud.py CAPTURE

CAPTURE is the raw byte stream `i8080 play games/invaders.bin` wrote to its
pty (full-frame braille redraws, one status-line write on row 65 per frame;
the attract screen persists for the whole capture).

Ground truth — external, hardcoded, NOT this program's output:
  * the readable 5x7 letterforms of "SPACE INVADERS" below — the classic
    5x7 pixel-font shapes of each letter (S P A C E   I N V A D E R S),
    written out as a person reads them: the E stem on the LEFT, the C
    opening RIGHT, N's diagonal running upper-left to lower-right, etc.
    A horizontally mirrored font cannot match these;
  * the game's documented title layout (games/invaders.asm DRAWTITLE:
    TITLEMSG at col 14, game row 6; each char a 5x7 cell glyph with a
    6-cell advance; game row r = display row r, because ROWTAB puts game
    row r at VRAM row 63-r and render_grid reads VRAM row 0 as the grid
    bottom; a lit cell is braille U+28FF (VRAM 0FFh, the game's PSET),
    a blank cell U+2800 (VRAM 00h, PCLR));
  * the cell convention the FONT comment states and DRAWBITS implements:
    bit i = cell i left to right — RAR consumes bit 0 first, into the
    leftmost cell. The decoder here reads cells left-to-right, exactly
    as the convention promises.

The check passes only if the capture shows the title, the LAST (stable)
titled frame decodes exactly to the readable reference (the game's
DRAWTITLE can straddle a frame-budget boundary, so the first couple of
titled frames may catch it mid-draw — partial), and a majority of titled
frames match exactly (stability). Unlike checks/score_hud.py, which
derives its expected pixels from the game's own FONT table (vacuous on a
mirrored font), this reference is hardcoded from the readable letterforms,
so the T1 mirrored-font defect fails it.
"""
import sys
from pathlib import Path

ROWS, COLS = 64, 112
STATUS_ROW = 65  # the CLI's status line row (1-based); its write ends a frame

# DRAWTITLE: TITLEMSG at col 14, game row 6; 14 chars ("SPACE INVADERS"),
# 5 cells wide, 6-cell advance -> cols 14..96, rows 6..12.
TITLE_COL, TITLE_ROW, CHAR_W, ADV = 14, 6, 5, 6
TITLE = "SPACE INVADERS"

# Readable 5x7 letterforms (external reference: the classic pixel-font
# shapes of each letter, as a person reads them). '#' = lit cell.
REF = {
    "S": (".###.",
          "#...#",
          "#....",
          ".####",
          "#....",
          "#...#",
          ".###."),
    "P": ("####.",
          "#...#",
          "#...#",
          "####.",
          "#....",
          "#....",
          "#...."),
    "A": (".###.",
          "#...#",
          "#...#",
          "#####",
          "#...#",
          "#...#",
          "#...#"),
    "C": (".###.",
          "#...#",
          "#....",
          "#....",
          "#....",
          "#...#",
          ".###."),
    "E": ("#####",
          "#....",
          "#....",
          "####.",
          "#....",
          "#....",
          "#####"),
    "I": (".###.",
          "..#..",
          "..#..",
          "..#..",
          "..#..",
          "..#..",
          ".###."),
    "N": ("#...#",
          "##..#",
          "#.#.#",
          "#..##",
          "#...#",
          "#...#",
          "#...#"),
    "V": ("#...#",
          "#...#",
          "#...#",
          "#...#",
          "#...#",
          ".#.#.",
          "..#.."),
    "D": ("####.",
          "#...#",
          "#...#",
          "#...#",
          "#...#",
          "#...#",
          "####."),
    "R": ("####.",
          "#...#",
          "#...#",
          "####.",
          "#.#..",
          "#..#.",
          "#...#"),
    " ": (".....",) * 7,  # a space glyph draws nothing
}


def parse_frames(raw: bytes):
    """Frames of the capture: a frame ends at the status-row (65) cursor
    move. Returns a list of 64x112 grids of braille code points."""
    grids = []
    grid = [[0x2800] * COLS for _ in range(ROWS)]
    cur_r = cur_c = 0
    b, n = 0, len(raw)
    while b < n:
        ch = raw[b]
        if ch == 0x1B and b + 1 < n and raw[b + 1] == 0x5B:
            j = b + 2
            params = b""
            while j < n and not (0x40 <= raw[j] <= 0x7E):
                params += bytes([raw[j]])
                j += 1
            if j < n and raw[j] == 0x48:  # CSI r;c H — absolute cursor position
                parts = params.decode("ascii", "replace").split(";")
                try:
                    cur_r = int(parts[0]) - 1
                    cur_c = int(parts[1]) - 1 if len(parts) > 1 else 0
                except (ValueError, IndexError):
                    pass
                if cur_r == STATUS_ROW - 1:
                    grids.append([row[:] for row in grid])
            b = j + 1
            continue
        if ch >= 0x20:
            if ch >= 0xE0 and b + 2 < n:
                cp = ((ch & 0xF) << 12) | ((raw[b + 1] & 0x3F) << 6) | (raw[b + 2] & 0x3F)
                b += 3
            elif ch >= 0xC0 and b + 1 < n:
                cp = ((ch & 0x1F) << 6) | (raw[b + 1] & 0x3F)
                b += 2
            else:
                cp = ch
                b += 1
            if 0x2800 <= cp <= 0x28FF and 0 <= cur_r < ROWS and 0 <= cur_c < COLS:
                grid[cur_r][cur_c] = cp
                cur_c += 1
            continue
        b += 1
    return grids


def art_region(grid):
    """The 7 rows x 83 cols of the title region as '#'/'.': a cell is lit
    when its braille value is not the blank U+2800 (PSET writes VRAM 0FFh,
    PCLR 00h — anything else is not a title cell)."""
    return [
        "".join(
            "#" if grid[TITLE_ROW + r][TITLE_COL + c] != 0x2800 else "."
            for c in range(len(TITLE) * ADV - (ADV - CHAR_W))
        )
        for r in range(7)
    ]


def decode_title(region):
    """Decode the region into TITLE: every glyph must match its readable
    reference. Returns (ok, mismatches) where mismatches lists
    (char_index, got_rows)."""
    mismatches = []
    for i, ch in enumerate(TITLE):
        got = tuple(
            "".join(region[r][i * ADV + c] for c in range(CHAR_W))
            for r in range(7)
        )
        want = REF[ch]
        if got != want:
            mismatches.append((i, ch, got))
    return (not mismatches), mismatches


def art(region):
    return "\n".join(region)


def main():
    if len(sys.argv) != 2:
        sys.exit("usage: title_hud.py CAPTURE")
    raw = Path(sys.argv[1]).read_bytes()
    grids = parse_frames(raw)
    titled = [g for g in grids if "#" in "\n".join(art_region(g))]
    print(f"frames={len(grids)} title_frames={len(titled)}")
    if not titled:
        sys.exit(
            "title_hud: FAIL: the capture never shows the title region "
            "(game rows 6-12, cols 14-96) — is this the attract screen?"
        )
    # The game's DRAWTITLE can straddle a frame-budget boundary, so the first
    # couple of titled frames may catch the title mid-draw (partial). The
    # attract screen is otherwise stable: the LAST titled frame is the fully
    # drawn title. Assert it decodes exactly to the readable reference, and
    # require a majority of titled frames to match too (stability — guards
    # against a single fluke frame). A mirrored font matches nothing.
    exact = 0
    for g in titled:
        ok, _ = decode_title(art_region(g))
        if ok:
            exact += 1
    last_ok, last_mism = decode_title(art_region(titled[-1]))
    print(f"exact-match frames: {exact}/{len(titled)}")
    if not last_ok:
        region = art_region(titled[-1])
        print("the last (stable) titled frame decodes as (want "
              f"{TITLE!r}):")
        print(art(region))
        for i, ch, got in last_mism:
            print(f"  char {i} {ch!r}: got")
            print("    " + "\n    ".join(got))
            print(f"  want (readable {ch!r}):")
            print("    " + "\n    ".join(REF[ch]))
        sys.exit(
            "title_hud: FAIL: the stable attract title does not read "
            f"{TITLE!r} — the braille glyphs are wrong (e.g. mirrored: T1)"
        )
    if exact * 2 < len(titled):
        sys.exit(
            f"title_hud: FAIL: only {exact}/{len(titled)} titled frames read "
            f"{TITLE!r} exactly — the title is not stably readable"
        )
    print(
        f"title_hud: PASS: the stable attract title reads {TITLE!r} "
        f"({exact}/{len(titled)} titled frames exact)"
    )
    sys.exit(0)


if __name__ == "__main__":
    main()
