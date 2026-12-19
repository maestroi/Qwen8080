# HINTS

## M3a-2k — the fixture's two machine-dependent layers audited; the IN-gate port defect is the cause; land it WITHOUT the CLI quiet (that variant regressed the tape load)

### Audit conclusions (the item's two named layers)

- **Layer (a) `.incheck` gate — REAL DEFECT, the cause.** main.asm:102-117:
  `xor a; in a,(0xfe); cp 0xbf` ("just MIC bit is zero"); the mismatch path
  prints "FAILED / IN FE:xx / Expected:BF" and returns failure — the 9 IN-family
  tests (tests.asm `db incheck`: IN A,(N), IN R,(C), IN (C), INI/IND/INIR/INDR
  and the two ->NOP' variants — ALL after 089; verified: the `name` lines put
  them at ~095+, after LDIR->NOP'=089/LDDR->NOP'=090) are skipped-as-FAILED
  unless IN(0xFE)==0xBF at every gate check (changes.txt 1.1). On our machine
  the gate-time read is **0xFF, not 0xBF**, for two stacked reasons:
  1. `i8080-core/src/lib.rs:2686` — `SpectrumBus` quiet EAR default is
     `ear: true`, so a quiet IN(0xFE) reads 0xFF (bit 6 = 1). The author's
     48K read 0xBF (bit 6 = 0) at every gate (his suite passed the gate).
  2. `i8080-cli/src/tape_feed.rs:200-203` — during/after a tape run the feed
     drives EAR; the z80doc code-pair feed's LAST edge (the ROM's last-bit
     measurement edge) leaves the wire HIGH (leader_edges2=1532 even → sync
     edge low → last-bit end level low → measurement edge flips HIGH), so the
     gate-time read is 0xFF regardless of the bus default.
  On the CURRENT run the gate is never reached (the 089 livelock comes first)
  — so the IN tests neither ran nor were skipped-as-FAILED on our runs; the
  defect stands for when the suite passes 089 (and for `Result: all tests
  passed.` in M3a-2c).
- **Layer (b) printchr ei window — NOT a cause (harmless).** main.asm:9 `di`
  is the suite's first instruction → the IM1 handler never runs during tests
  (our `service_irq` requires `int_on`); print.asm:67-80 `printchr`
  (`push iy; ld iy,0x5c3a; push de; push bc; exx; ei; rst 0x10; di; exx; pop`)
  is the only handler opportunity; the handler (real ROM 0x0038) is net-zero
  on registers/stack/test memory; its only writes — frame counter 0x5C78 and
  the (iy+64)=0x5C7A wrap write — are unobservable: no `5c78`/`5c7a` anywhere
  in the fixture's src (grep re-verified this pass), and the suite runs < 65536
  frames (no wrap). The wiki's blanket "the handler never runs" needed the
  printchr caveat, but in effect it holds for the schedule.
- **The 089 wall stands** (ruled-exhausted per DIRECTION — not re-entered):
  neither layer touches the 089 schedule; the Z=1 livelock is RAM-independent.
  The item's 090+/Result gate fails honestly at 60000 frames — record it, no
  MILESTONE-MET (the loop's standing ruling: honest failure is not a rejection
  ground; the PREVIOUS attempt was rejected only for the load regression below
  plus missing its recording).

### The regression that killed the previous attempt — do NOT re-add it

The failed attempt (`.git/openloop-attempt-20261219-014411.846626553.patch`)
landed the core `ear: false` default PLUS a CLI quiet: `PairFeed::tick`
(`i8080-cli/src/spectrum.rs`) on last-segment retire does
`clear_ear_feed(); set_ear(false)`. That QUIETS EAR MID-DECODE: instrumented
reproduction (scratch /tmp/opencode/m3a2k) — `FEED-START pair=0
t=30335264 active_end=285166498`; `RETIRE t=285166502 pc=05f5`;
`QUIET-SET t=285166502 pc=05f5`; the 60000-frame run then ends on
`Bytes: z80doc` + `R Tape loading error, 10:2` (fixture never loads). Root
cause: the feed timeline ends at the last edge, but the ROM's decode of the
last block is still running at that instant (pc 0x05F5 = the tape decode loop)
— set_ear(false) flips EAR mid-decode → phantom/missed edge → tape error.
Core-only (ear:false, CLI hunk reverted) loads fine (verified). The replacement
below never touches EAR during decode.

### (1) Root cause — file:line

- `i8080-core/src/lib.rs:2686` — `ear: true` (quiet IN 0xFE reads 0xFF; the
  author's machine reads 0xBF — main.asm:104 `cp 0xbf`, :117 "Expected:BF").
- `i8080-cli/src/tape_feed.rs:200-203` — the last block's measurement edge can
  leave the wire HIGH (z80doc code pair: leader_edges2=1532 even), so the
  post-tape gate-time IN(0xFE) reads 0xFF ≠ 0xBF.
- (Regression source, excluded from the fix: `i8080-cli/src/spectrum.rs`
  PairFeed::tick retire-quiet — see above.)

### (2) The exact edit (fix diff ≤ 40 lines; tests listed after)

```diff
--- a/i8080-core/src/lib.rs
+++ b/i8080-core/src/lib.rs
@@ -2683,7 +2683,7 @@ impl SpectrumBus {
             border: 0,
             keys: [0; 8],
             saw_key: false,
-            ear: true,
+            ear: false,
             seen: 0,
             irq_pending: None,
             scr_hold: false,
--- a/i8080-cli/src/tape_feed.rs
+++ b/i8080-cli/src/tape_feed.rs
@@ -198,6 +198,15 @@ impl TapeFeed {  (new_blocks body, last-block tail)
             if i == nblocks - 1 {
                 level = !level;
                 edges.push((t, level));
+                // M3a-2k: if the measurement edge left the wire HIGH, drop
+                // it one pulse later to the quiet level (bit 6 = 0) so a
+                // post-tape IN(0xFE) reads the z80doc gate's 0xBF without
+                // any mid-decode quiet (the CLI-quiet variant fired while
+                // the ROM was still decoding — pc 0x05F5 at retire — and
+                // gave `R Tape loading error, 10:2`).
+                if level {
+                    level = false;
+                    edges.push((t + BIT_RESET_PULSE, level));
+                }
             }
```

Also update the three stale "reads 1" doc comments in lib.rs (lines ~2651,
~2677, ~2799) to "quiet reads 0 — the z80doc author's 48K read 0xBF at the
`.incheck` gate; GOAL excludes the MIC/EAR speaker circuitry" (text from the
failed attempt's patch, which is otherwise correct for lib.rs).

**Tests (TDD — failing FIRST, red on HEAD, in the same increment):**
- `i8080-core/tests/sp_in_fe.rs` — NEW file, verbatim from the failed attempt's
  patch (hunk `diff --git a/i8080-core/tests/sp_in_fe.rs`): two tests pinning
  the quiet bus read 0xBF (`in_fe_quiet_reads_bf`) and the tape-high read 0xFF
  (`in_fe_tape_high_reads_ff`). Red on HEAD: `left: 255, right: 191`.
- `i8080-core/tests/spectrum_bus.rs` — re-record `keyboard_in_half_rows`
  golden idle 0xFF→0xBF (verbatim hunk in the same patch; the old 0xFF came
  from the "no tape: 1" reading of the 48K reference — the fixture's stable
  0xBF observation settles the quiet value). Red on HEAD with the new golden.
- `i8080-cli/tests/sp_feed_tail.rs` — NEW file (not in the patch; full text):

```rust
//! M3a-2k — the feed's post-tape EAR level and the z80doc `.incheck` gate:
//! the measurement edge may leave the wire HIGH (z80doc code pair,
//! leader_edges2=1532 even); the feed drops it one pulse later to the quiet
//! level so the post-tape IN(0xFE) reads the gate's 0xBF. (The CLI-quiet
//! variant fired mid-decode — pc 0x05F5 at retire — tape error 10:2.)
use i8080_cli::tape_feed::{TapeFeed, BIT_RESET_PULSE, LEADER_PULSE};

fn one_block_tap() -> Vec<u8> {
    let mut tap = Vec::new();
    let mut body = vec![0xFFu8, 0x00];
    let chk = body.iter().fold(0u8, |a, &b| a ^ b);
    body.push(chk);
    tap.extend_from_slice(&(body.len() as u16).to_le_bytes());
    tap.extend_from_slice(&body);
    tap
}

const LEADER_EDGES_EVEN: u64 = 6;

#[test]
fn high_measurement_edge_is_followed_by_a_quiet_low_edge() {
    let feed = TapeFeed::new(&one_block_tap(), 0, LEADER_EDGES_EVEN, 1400).unwrap();
    let end = feed.end_time();
    assert!(!feed.sample(end), "at the feed's end the wire is quiet-low");
    assert!(!feed.sample(end + 10 * LEADER_PULSE), "past the end");
    let e = feed.edges();
    let last = e.len() - 1;
    assert!(!e[last].1, "the last edge is the quiet-low one");
    assert!(e[last - 1].1, "the measurement edge flips the wire high");
    assert_eq!(e[last].0 - e[last - 1].0, BIT_RESET_PULSE, "one pulse past");
}

#[test]
fn low_measurement_edge_needs_no_quiet_edge() {
    let feed = TapeFeed::new(&one_block_tap(), 0, 5, 1400).unwrap();
    let e = feed.edges();
    let last = e.len() - 1;
    assert!(!e[last].1, "the measurement edge flips the wire low");
    assert!(!feed.sample(e[last].0 + 10 * LEADER_PULSE), "the tail is low");
}
```

Red on HEAD: `high_measurement_edge_is_followed_by_a_quiet_low_edge` fails
(the tail sits high); the second test is a regression pin (green both ways —
the odd-leader synthetic shape the existing tape_feed.rs structure tests pin
as "one end edge" is untouched: the quiet edge is conditional on the
measurement edge being HIGH).

**NO change to `i8080-cli/src/spectrum.rs`** — the PairFeed retire-quiet and
`clear_ear_feed` are dropped (the regression). No change to any check.

### (3) Verification

```sh
cargo test -q -p i8080-core --test sp_in_fe --test spectrum_bus   # red first (255 vs 191), green after
cargo test -q -p i8080-cli --test sp_feed_tail                    # red first, green after
cargo test -q -p i8080-core && ./verify.sh                        # verify: OK (fmt/clippy/all tests)
sh checks/sp01.sh && sh checks/sp02.sh                            # PASS
d=fixtures/z80test && f=$(find "$d" -name 'z80doc.tap' | head -1) && timeout 1800 ./target/release/i8080 spectrum "$f" --headless --frames 60000 --screenshot /tmp/opencode/sp-bm.png
python3 checks/text.py /tmp/opencode/sp-bm.png | grep -c 'R Tape loading error'   # MUST be 0 — the load still works (the previous attempt's regression); screen shows the suite (garbled pass-5 text), NOT a tape error
python3 checks/text.py /tmp/opencode/sp-bm.png | grep -qE '^09[0-9]|^1[0-9][0-9]|Result'  # FAILS honestly (089 wall) — expected; record, no MILESTONE-MET
```

All of the above was run in the scratch tree (/tmp/opencode/m3a2k) with exactly
these edits: verify OK, sp01/sp02 PASS, sp_in_fe 2/2, sp_feed_tail 2/2,
spectrum_bus 4/4, sp_cast_feed/sp_tape_decode/sp_tape_corrupt/tape_feed green,
60000-frame z80doc loads (suite screen, no tape error), grep-count 0 (089 wall).

### (4) Record in wiki/Z80doc Stall.md + NOTES.md

- Wiki: adapt the failed attempt's wiki hunk (in the patch) — keep the layer-(a)
  defect finding and the layer-(b) harmless finding; REPLACE its "Landed (2)
  CLI — after the LAST tape segment retires..." with: the CLI retire-quiet is a
  measured dead end (QUIET-SET at retire fires with the ROM still decoding,
  pc=0x05F5 → `R Tape loading error, 10:2`; instrumented log in NOTES); the
  landed fix is the feed's conditional quiet-low edge (tail 0xBF, no mid-decode
  touch; sp_cast_feed's inter-segment HIGH-prior-level anchor untouched because
  the edge is conditional and real). Keep the blanket-quiet dead-end note
  (ear_at past EVERY end broke sp_cast_feed). State: the 089 wall stands, the
  090+/Result gate fails honestly at 60000 frames, no MILESTONE-MET.
- NOTES: the session entry must record BOTH the honest grep-0 failure AND the
  load-success observation (suite screen, `grep -c 'R Tape loading error'` = 0)
  — the previous attempt was rejected precisely for missing the screen
  regression while claiming "honest failure".

### (5) Pitfalls / dead ends (from NOTES.md — do not re-enter)

- Do NOT re-add the CLI PairFeed retire-quiet / `clear_ear_feed` (regression,
  above). Do NOT make `TapeFeed::ear_at`/`sample` return quiet-LOW past EVERY
  segment's end (blanket quiet broke sp_cast_feed — the inter-segment LD_START
  anchor needs a HIGH prior level for pulse 0's falling edge); the landed edge
  is conditional (only when the measurement edge is HIGH) and one pulse later.
- Do NOT re-derive the 089 schedule, do NOT re-add a trace harness, do NOT hunt
  the 089 escape (ruled exhausted: 12 attempts; the ruled-out areas stay ruled
  out — per-instruction sst 1000/1000, sim-vs-emulator capture diff
  byte-identical, zero-pass/65536 fold routes, in-schedule IRQ net-zero, count
  audit, BC=4/5 escape, livelock RAM-independence).
- The sst ed 4c / a7-class goldens stay accepted-red — do NOT edit them.
- sp01/sp02/verify stay green WITHOUT editing the checks; the item's check
  command is never weakened.
- Harness tools (z80harness.py/z80sweepcmp.py) stay means, never the
  deliverable; the blocked tool item's commit stays blocked; `git status`
  stays clean of untracked binaries/dumps.
- The 090+/Result gate fails honestly (the 089 wall) — that is the expected
  outcome of this rung; no MILESTONE-MET claim. An honest failure with no
  regression and full recording is the loop's accepted form here.
- TDD order: tests FIRST (red on HEAD — sp_in_fe `left: 255, right: 191`;
  sp_feed_tail tail-high), then the two product lines, same increment.