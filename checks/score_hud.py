#!/usr/bin/env python3
"""Assert the score HUD is OBSERVABLE in a pty capture of the real product.

usage: score_hud.py CAPTURE

CAPTURE is the raw byte stream `i8080 play games/invaders.bin` wrote to its
pty (full-frame braille redraws, one status-line write on row 65 per frame).

Ground truth — reference material, not this program's output:
  * the FONT table in the committed games/invaders.asm (37 glyphs x 7 row
    bytes; glyphs 1-10 are '0'-'9'),
  * the game's documented HUD layout (four score digits at game rows 0-6,
    columns 1/5/9/13, each a 5x7 cell glyph, bit i = cell i),
  * GOAL.md's video map as rendered by i8080-cli's render_grid: display row
    cy takes VRAM row 63-cy and a VRAM byte v is emitted as braille
    U+2800+v — so a captured braille cell's value minus 0x2800 IS the VRAM
    cell byte (0FFh lit, 00h blank; the game's PSET/PCLR).

The check passes only if, among the frames that show the playing field (the
lives bars at game row 0, cols 92+ are visible — DROWNLIVES runs only in
play):
  1. the correct 0000 HUD pattern appears at least once — the HUD renders
     the score faithfully, not a constant garble; and
  2. at least two distinct HUD regions appear — the score changes in the
     capture once a hit lands.

Before the DRAWDIGITS/DTEXT fix this failed both ways: digit 2-4 divided the
DIGBUF pointer (clobbered HL) instead of the DIVB remainder, so the garble
was constant from game start (no 0000 pattern, one distinct region ever —
QA's 74.6s-of-fire finding), and DTEXT's DCR-before-draw ate every glyph's
7th row.
"""
import sys
from pathlib import Path

ROWS, COLS = 64, 112
STATUS_ROW = 65          # the CLI's status line row (1-based); its write ends a frame
HUD_ROWS, HUD_COLS = 7, 18   # game rows 0-6, cols 0-17: the score HUD span
LIVES_COL0 = 92          # lives bars: game row 0 from col 92
DIGIT_COLS = (1, 5, 9, 13)


def parse_font(asm_path: Path):
    """The FONT table from the committed source: 37 glyphs x 7 row bytes."""
    bytes_ = []
    in_font = False
    for line in asm_path.read_text().splitlines():
        t = line.strip()
        if t.startswith("FONT:"):
            in_font = True
        elif in_font and not t.startswith("DB"):
            break
        if not in_font:
            continue
        body = t.split("DB", 1)[1] if "DB" in t else ""
        body = body.split(";")[0]
        for tok in (x.strip() for x in body.split(",")):
            if not tok:
                continue
            if tok[-1] in "Hh":
                bytes_.append(int(tok[:-1], 16))
            else:
                bytes_.append(int(tok))
    if len(bytes_) != 37 * 7:
        sys.exit(f"score_hud: expected 259 FONT bytes in {asm_path}, got {len(bytes_)}")
    return [bytes_[i * 7:(i + 1) * 7] for i in range(37)]


def expected_hud(score: int, font) -> bytes:
    """The HUD flat bytes (rows 0-6 x cols 0-17) for `score`, in VRAM cells:
    four digits, capped at 9999, glyph = font[digit+1], bit i -> cell i."""
    capped = min(score, 9999)
    digits = (capped // 1000 % 10, capped // 100 % 10, capped // 10 % 10, capped % 10)
    g = bytearray(HUD_ROWS * HUD_COLS)
    for i, d in enumerate(digits):
        glyph = font[d + 1]
        for row in range(7):
            for bit in range(5):
                if glyph[row] & (1 << bit):
                    g[row * HUD_COLS + DIGIT_COLS[i] + bit] = 0xFF
    return bytes(g)


def parse_capture(raw: bytes):
    """Frames of the capture: a frame ends at the status-row (65) cursor move.
    Returns a list of (hud_region_bytes, lives_bars_visible)."""
    grid = [[0] * COLS for _ in range(ROWS)]
    cur_r = cur_c = 0
    frames = []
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
                    region = bytes(
                        grid[r][c] for r in range(HUD_ROWS) for c in range(HUD_COLS)
                    )
                    lives = any(grid[0][LIVES_COL0:])
                    frames.append((region, lives))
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
                grid[cur_r][cur_c] = cp - 0x2800
                cur_c += 1
            continue
        b += 1
    return frames


def art(region: bytes) -> str:
    return "\n".join(
        "".join("#" if region[r * HUD_COLS + c] else "." for c in range(HUD_COLS))
        for r in range(HUD_ROWS)
    )


def main():
    cap_path = Path(sys.argv[1])
    raw = cap_path.read_bytes()
    asm_path = Path(__file__).resolve().parent.parent / "games" / "invaders.asm"
    font = parse_font(asm_path)
    frames = parse_capture(raw)
    play = [region for region, lives in frames if lives]
    print(f"frames={len(frames)} play_frames={len(play)}")
    if not play:
        sys.exit(
            "score_hud: FAIL: the capture never shows the playing field "
            "(no lives bars at game row 0, cols 92+ in any frame)"
        )
    want0 = expected_hud(0, font)
    regions = set(play)
    if want0 not in regions:
        print("score HUD never shows a correct 0000; distinct play regions:")
        for reg in list(regions)[:6]:
            print(art(reg))
        print("expected 0000:")
        print(art(want0))
        sys.exit(
            "score_hud: FAIL: the score HUD is not faithful (no 0000 pattern "
            "at game start — a constant garble, as before the DRAWDIGITS fix)"
        )
    if len(regions) < 2:
        print(f"only one distinct HUD region across {len(play)} play frames:")
        print(art(play[0]))
        sys.exit(
            "score_hud: FAIL: the score HUD never changed during play — hits "
            "are not observable (the pre-fix garble was constant)"
        )
    print(f"distinct play HUD regions: {len(regions)}")
    for reg in sorted(regions):
        print(art(reg))
    print("score_hud: PASS: the HUD shows 0000 and changes as the score changes")
    sys.exit(0)


if __name__ == "__main__":
    main()