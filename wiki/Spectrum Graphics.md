# Spectrum Graphics

M6b: `i8080 spectrum --graphics` sends the machine's picture as real pixels —
the headless `render_frame` RGB frame (352x288, the 256x192 screen inside its
48px border) — instead of coloured text blocks. TERM picks the emitter
(`graphics.rs`): kitty gets its own protocol, every other terminal sixel.

## The two emitters (graphics.rs, our build)

- **kitty** (`spectrum_kitty_frame`): the kitty graphics protocol APC control
  `ESC_G a=T,i=1,q=2,f=100,t=f,s=W,v=H,c=cols,r=rows ; base64(path) ESC\` —
  the picture is a colour PNG written to a per-process temp file and the
  payload is the base64 of its path (the file-transfer action; the same shape
  `kitten icat` uses — the inline-payload variants drew nothing in kitty per
  the `play --graphics` notes). `c`/`r` scale the placement to the cells;
  the terminal keeps the aspect — the letterbox. **verified** for the stream
  shape against the item check's decode (`.git/openloop-evidence/m6b-graphics.txt`).
- **sixel** (`spectrum_sixel_frame`): one DCS `ESC P q … ESC \`: register 0
  black background (`#0;2;0;0;0`), one `#n;2;r;g;b` register per distinct
  frame colour (≤16), per 6-row band the black plane (`#0` + fully-lit `~`
  run) then one plane per colour register (a column's sixel carries that
  register's pixels, `?` where it has none, `!N` RLE for runs of 4+); bit 0
  of a sixel is its top pixel, `$` CR, `-` band feed (VT3xx syntax). Integer
  letterbox upscale `k = min(cols*8/352, rows*16/288)` clamped 1..=6; the
  spare axis is the terminal's own background. **verified** by the item check
  (decode equals the headless picture, k=1 at the pty's default size).
- The colours are the 215/255 convention palette (wiki/Spectrum Attributes —
  **theory**, no primary-source table; GOAL says look it up in REFERENCES.md,
  which holds none).

## The check (checks/graphics_decode.py + test_graphics_decode.py)

The pty-driven check decodes each captured stream back to pixels — the APC
payload's base64 path read back with the independent png.py reader, the
sixel's registers/RLE decoded from the VT3xx syntax — and diffs against the
headless frame-300 screenshot (the sixel's k divided out): the transmitted
picture equals the headless picture. The decoder's own tests build the
streams and the reference PNG by hand from the protocol syntax (never from
our emitters) and fail on a one-pixel flip. **verified** (5 tests green;
the check seen failing on the 1 s drive below).

## Traps found this session

- **pty_drive.py strips a raw 0x1d**: Python's `str.strip()` counts 0x1d as
  whitespace, so an action line ending in a raw Ctrl-] byte becomes `send` +
  empty — nothing is sent and the drive times out (rc 2). The escaped form
  `send \x1d` (backslash text, decoded by pty_drive's unicode_escape) works.
  LESSONS already mandated it; the PLAN M6b line's raw form could never pass
  — repaired by indented continuation (LAST wins). **verified** (raw form
  rc 2 twice, escaped form rc 0).
- **The boot screen is not up at 1 s**: the ROM's display init paints the
  screen around frame ~120 (sp01: the border write is the only OUT in the
  first 100 frames; the copyright completes ~frame 120), so a 1 s pty drive
  (frames 1-53) transmits a black screen region — 48845 px from the frame-300
  reference. The check's drive sleeps 7 s (frames ~1-350, inside the static
  copyright window — no keys, no flashing) before Ctrl-]. **verified** (the
  1 s run's decode: screen region black, diff 48845).
- The pty's default window size is 0x0, so `crossterm::terminal::size()`
  gives (0,0) and the emitters' `cols.max(1)`/clamp keeps k=1 — the decode
  compares at 1:1. **verified** (the check's k=1 decode).
## sp06 — the M6 gate (2026-12-19)
- checks/sp06.sh gates the whole milestone: headless frame-300 shot vs the transmitted kitty/sixel `--graphics` pictures (both via graphics_decode.py), the crafted attr.sna (flash swap 16 frames apart, bright green), and ANSI coloured text blocks without `--graphics`. **verified** (our build: `./checks/sp06.sh` -> `sp06: PASS`; negative: SP06_FRAMES=30 -> FAIL, the pre-display-init reference vs the transmitted copyright picture).
- Two check-script defects found and repaired (product untouched): the script's inline decoders assumed the pre-M6b screen-only 256x192 stream (the product correctly transmits the full framed 352x288 picture), and `grep -q $'\x1b\['` is bash-only ANSI-C quoting that under `#!/bin/sh` (dash) searched for the literal `$\x1b\[` — now `$(printf '\033')\\[`. **verified** (both failure messages reproduced; repaired run PASS).
