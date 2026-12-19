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

## The fix (verified, our build)

- GOAL's non-goals: "loading at real tape speed with border stripes" — so a
  tape run races at the host's speed, the same "as fast as the host can" as
  headless (this host: 1000 headless frames in 0.084 s). `run_tty_inner`
  keeps the pacer only when no pair feed is active (`let paced =
  pairs.is_none()`); snapshot boots stay real-time. The item check verbatim
  (`openloop play` sleep 15 + `grep '[▀▄█]'` the captured screen) →
  "play: 4 steps passed" + grep 0 — the 15 s screen holds the game's menu
  blocks; the loading picture and the game land within a second or two.
- TDD: `i8080-cli/tests/sp_tty_cast_load.rs` (12 s tty_ptycap capture holds
  ▀▄█) red on the pre-fix code (grid all spaces at 12 s), green after.
  `sp_tty_tape.rs` re-pinned: its final-grid assertion (`row 23 empty at the
  end`) pinned the pre-fix blank-during-load end state; at host speed the
  end screen is the game's menu — the test now proves the intent directly
  (copyright blocks on row 23 in the stream, then a non-block write clearing
  it: the autostart key).
- Dead end avoided: pacing the art in gradually (e.g. 4× speed) can't show
  the game within the check's 15 s either (the game needs ~9000 frames);
  host speed is the only rate that meets "the loading picture (and the game)
  visible within a few seconds".

Related: [[Castaway Sp04 Gate]] (the headless art gate), [[Castaway Loader
Death]] (the loader's IM 2 cause).