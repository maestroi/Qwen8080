# Terminal Tape Feed

`i8080 spectrum <file>` in a real terminal (fix item, 2026-12-19, commit 232cfb6):
`spectrum.rs`'s `run_tty_tape` runs the same session as bare `run_tty` with the
tape wired in exactly the way `run_tape_machine_hooked` wires it headless —
first block pair's `TapeFeed` anchored at `feed_start_frame`, the
`autostart_events` `LOAD ""`/`RUN` keys applied per frame, `PairFeed` armed at
the RUN frame with `set_scr_hold(true)`, later pairs ticked per 4T chunk inside
the frame. `main.rs`'s `a tape needs --headless` refusal is gone; `.z80`/`.sna`
still get the headless path's own parse error until M5a (headless does not
support them either — **verified**: `run_headless_tape` → `split_tap` error).

Screen facts observed on the Castaway tap (our build, headless screenshots +
the pty capture — **verified** about our build):
- The ROM editor draws the K-mode keyword upper-case: mid-type frame 250 shows
  `LOAD "L` (text.py on a 250-frame headless run) — a test needle is `LOAD`,
  not `Load`.
- RUN lands ~frame 310 (feed1 is short); the program's CLS blanks the screen
  from ~frame 320 through the code-block load; the game's own screen appears
  ~frame 8955 (M4c-3 record). A 12 s tty session (~600 frames) therefore ends
  on a blank screen — the proof is the boot copyright drawn, then cleared by
  the autostart's first key, and `LOAD` seen in the stream history.
- The item check (`openloop play` + castawy.tap) captures the copyright line
  at 3 s (~frame 150, before the 200-frame autostart) and exits 0 on Ctrl-].

The terminal rendering (fix item, 2026-12-19, commit 29b7ba4; QA re-open
fixed in d885616): `run_tty`'s `redraw` used to draw the DISPLAY FILE's
codes as charset characters, so a game that draws its picture into the 0x4000
bitmap showed a blank terminal (the ux report's M4/M6 gap). It now draws the
machine's real picture via `block_grid` (spectrum.rs, pub): 64x24 cells of
4x8 px, one block glyph each (quadrant/half/full), attr ink/paper/bright +
the 16-frame flash swap — the same pixels `render_frame` makes headless.
The first block_grid (29b7ba4) had a mapping bug **ruled out by QA's
re-capture**: it passed the cell's PIXEL column (cx*4) where `screen_addr`
wants the BYTE column (0-31), so every cell cx>=1 read the wrong memory —
a static repeating-tile texture, not the machine's screen (the `grep
'[▀▄█]'` needle passed on garbage). Fix: `screen_addr(x0 >> 3, …)` (a 4-px
cell never straddles two bytes). **Verified** (our build): the tty machine's
state matches the headless machine at every dumped frame (0..6500, every 50
and 250 frames, pixel-diff 0 — the picture tracks the machine, no longer a
frozen texture); `sp_blocks_map.rs` pins the mapping (byte-column-1 pattern
lands in cells cx=2/3; the cell-by-cell render_frame agreement on the boot
screen, 159/1536 cells mismatched pre-fix) and `sp_blocks_title.rs` pins the
title screen at block resolution (frame 2250: every glyph = the quadrant OR
of the bitmap's ink pixels, render_frame's pixels = the bits in the attr
colours). The residual per-pixel gap on the title (6697/49152 px, 13.6%) is
the coarseness block glyphs carry — the logo's checkerboard bytes (0x55/0xaa)
are sub-quadrant detail; ink==paper cells make bitmap bits invisible in the
picture (a dominant-colour pixel heuristic misreads them — compare renderers
against the bitmap, not against recollected pixels). Consequence:
the tty tests' text needles ("Sinclair Research"/"HELLO") are gone —
verdict strings are pixels now; sp_tty_input.rs (charset decoded from
machine memory) and sp02 carry that machine-side proof.

TDD: `i8080-cli/tests/sp_tty_tape.rs` (pty_drive, skips unfetched fixture) —
red on pre-fix code (rc 1, refusal), green after. Related:
[[Castaway Loader Death]], [[Castaway Sp04 Gate]].