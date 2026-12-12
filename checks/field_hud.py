#!/usr/bin/env python3
"""Assert the playing field is still on screen in two tmux captures ~1 s
apart, and that the picture is changing between them — the real-speed
clause ("not a slideshow, not a blur") as played.

usage: field_hud.py CAPTURE1 CAPTURE2

CAPTURE is `tmux capture-pane -p` text of an 114x66 pane running
`i8080 play games/invaders.bin` (the item's check drives it: C coin, 1
start, capture ~3 s after start, again ~1 s later).

Ground truth — the real product's layout, verified against real captures
before this decoder was trusted:
  * on the no-key ATTRACT screen the lowest content is STARTMSG (ends at
    terminal row 49) and the bottom game rows 50-64 — the ship band — are
    BLANK (verified on a real attract capture: rows 50-64 all blank);
  * on the PLAYING FIELD the ship sits inside that band (game rows 55-56
    render at terminal rows 56-57; real captures show it at cols 56-59).
So a capture whose band is blank is the attract screen — the game already
ended or never started (a blur) — and two identical captures are a frozen
picture (a slideshow). PASS requires both captures' bands non-blank AND
the two captures to differ. The tap/hold clause stays covered by
m10_play/m12 (this decoder sends no keys).
"""
import sys
from pathlib import Path

BAND_FIRST, BAND_LAST = 50, 64  # terminal rows (0-based) of the ship band
BLANK_CELLS = {"\u2800", " ", ""}  # braille blank cell, space, nothing


def read_lines(path: str):
    return Path(path).read_text(encoding="utf-8", errors="replace").splitlines()


def band_ink(lines):
    """Count of non-blank braille cells in the ship band rows."""
    n = 0
    for i in range(BAND_FIRST, min(BAND_LAST + 1, len(lines))):
        n += sum(1 for ch in lines[i] if ch not in BLANK_CELLS)
    return n


def main():
    if len(sys.argv) != 3:
        sys.exit("usage: field_hud.py CAPTURE1 CAPTURE2")
    caps = [read_lines(p) for p in sys.argv[1:3]]
    for p, lines in zip(sys.argv[1:3], caps):
        if len(lines) <= BAND_LAST:
            sys.exit(
                f"field_hud: FAIL: {p} is not a 66-row tmux capture "
                f"({len(lines)} rows) — cannot read the ship band"
            )
    ink1, ink2 = band_ink(caps[0]), band_ink(caps[1])
    if ink1 == 0 or ink2 == 0:
        sys.exit(
            f"field_hud: FAIL: ship band (rows {BAND_FIRST}-{BAND_LAST}) is "
            f"blank in capture(s) 1/2 (ink {ink1}/{ink2}) — that is the "
            f"attract screen, not the playing field: the game ended or never "
            f"started (a blur), not real-speed play"
        )
    if caps[0] == caps[1]:
        sys.exit(
            "field_hud: FAIL: the two captures are identical — the picture "
            "is frozen between them (a slideshow), not the machine's real "
            "speed"
        )
    print(
        f"field_hud: PASS: ship band non-blank in both captures "
        f"({ink1}/{ink2} inked cells, rows {BAND_FIRST}-{BAND_LAST}) and the "
        f"captures differ — the field is on screen and animating"
    )
    sys.exit(0)


if __name__ == "__main__":
    main()
