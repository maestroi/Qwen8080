# Tty Tape Pace

Why the Castaway loading screen was a dead machine for 28 s, and what the
fix item (2026-12-19) landed.

## The defect (verified, our build)

- The tty session paces one frame per 19.968 ms of wall clock (`FramePacer`,
  spectrum.rs) so the boot screen is watchable — but the tape decodes at the
  ROM's own pulse rate in machine T-states (leader 2168T, bits 855/1710T,
  tape_feed.rs), so a tape run is real-tape-speed by construction: Castaway's
  loading art only appears after pair 1+2+3 decode. Measured headless
  (our build): frames 400-1300 are the loader's blank screen (400 = uniform
  215,215,215; 500-1300 = uniform black, diff vs the 1500 art 11883/15634),
  the art is at ~1400-1500 frames = 28 s at the real-time pace — the item's
  15 s capture is dead screen.
- The ROM's bit widths are not compressible: the loader measures each bit's
  own two pulses against $CB (0→194, 1→224 passes — tape_feed.rs comments,
  swept in tests/sp_tape_decode.rs); a faster feed misdecodes. So the art's
  frame (~1400) is pinned by the decode rate; headless frame-count semantics
  are unchanged (the 1500-frame sp-cast-load gate shows the art, diff 8666).

## The fix, v1 — race the whole tape session (verified, then QA-reverted)

- GOAL's non-goals: "loading at real tape speed with border stripes" — so
  0012d52 made a tape run race at the host's speed for its whole length
  (`let paced = pairs.is_none()`). The item check passed (the 15 s screen
  holds the game's menu blocks) — and QA (2026-12-19) reopened it: the tty
  game was dead to input.

## The QA regression — a game's input window is machine time (verified, our build)

- Racing the whole session leaves the machine hours of machine time ahead by
  the time a person types: measured tty rate 8.4k frames/s direct (67k frames
  at 8 s), 700 frames/s under `cargo test` — at 6-20 s the machine is at
  f4k-f170k, past any game's title window.
- The window, measured headless with keys files (our build): SPACE changes
  the screen at f1800-f8000 (diff 55449/55456 px vs the no-key frame) and
  does NOT at f10000+ (diff 0) — the title has gone; at f350000 the screen
  is a near-black fragment state (stable f10000-f350000, 262 lit samples).
  QA's tty mash (SPACE/O/P/Q over 10 s) post-fix: glyphs identical (h1==h2==
  h3); the pre-fix paced binary answers the same keys (title 478 block cells
  → 420 after). GOAL's Castaway clause (O/P/Q/SPACE in play) was broken.

## The fix, v2 — race the feed, pace after it (verified, our build, landed d7168de)

- `run_tty_inner` paces real time from the moment every tape pair has been
  handed to the wire (`PairFeed::done` = armed && all pairs started —
  Castaway: the last pair starts ~f1335, just before the game is up at
  ~f1500). Before that boundary the session races (the loading picture lands
  within a second); after it the machine runs at 50 fps, inside the input
  window for the ~170 s of real time a person takes to type. Pacing only at
  the last feed's END would leave ~20 s of window: Castaway's main block
  (26928 B) transmits for 7600 frames (measured: pair feeds f446-642,
  f643-1327, f1335-8935 — the tap's data blocks are 90/329/2031/26928 B,
  not the header's datalen fields).
- Item check verbatim: "play: 4 steps passed" + grep rc 0 (the 15 s screen
  holds the game's title blocks). TDD: `tests/sp_tty_cast_keys.rs` (30 s pty
  session via tools/tty_ptykeys.py: ≥100 block cells at 20 s, SPACE/O/P/Q at
  25-28 s change the glyphs, colour-insensitive) red on the parent
  (race-everything: keys dead; the pre-fix paced code: 0 block cells at 20 s),
  green after. sp_tty_cast_load / sp_tty_tape / sp_tty_input stay green.

Related: [[Castaway Sp04 Gate]] (the headless art gate), [[Castaway Loader
Death]] (the loader's IM 2 cause).