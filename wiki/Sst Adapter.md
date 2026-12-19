# Sst Adapter

The per-instruction ground-truth harness for the Z80 core: `i8080-core/examples/sst_adapter.rs`
(a test-only example binary, listed in TOOLS.md) is driven by
`/home/openloop/.local/bin/openloop sst --set z80 --op <file> -- <adapter>` over stdin/stdout
JSON — one SingleStepTests case in, one instruction executed, one resulting state out.

## The shadow-set gap (suite 08/09… families) — verified, fixed 2026-12-19
- **verified**: the adapter's state surface (`RegState`/`Cpu::set_state`) carried no shadow
  registers and reported none, so suite file `08` (EX AF,AF') failed 0/1000 — case "08 0000"
  (initial `af_=0xf647`) answered `a=0x0 f=0x0` instead of the suite's `a=0xf6 f=0x47`
  (evidence: the sst run's own diff line, this repo's NOTES.md 2026-12-19). The instruction
  itself was correct; this was an adapter gap, matching the DIRECTION ruling.
- Fix: `Cpu::shadow_regs()` getter (inverse of the existing `set_shadow`) + the adapter sets
  and reports `af_/bc_/de_/hl_`. TDD: `i8080-core/tests/sst_shadow_state.rs` (red E0599 →
  green; expected values from the suite's case "08 0000"). After: `--op 08` → 1000/1000,
  `--op d9` (EXX) → 1000/1000 (our build, against the reference suite).

## ED 55 — verified, fixed 2026-12-19 (suite ed 55 item)
- **verified** (reference suite, `~/.cache/openloop/sst/z80/ed 55.json`): ED 55 is a
  RETN-family return — pop PC from (SP) little-endian, SP += 2, IFF1 ← IFF2, every
  other register/flag/memory byte untouched. All 1000 cases agree (0 violations under
  that rule; 514 cases have iff1 ≠ iff2, pinning the copy direction both ways). The
  old build fell it to the ED catch-all no-op (pc += 1, first case "ED 55 0000":
  pc 0xCE49 vs the golden's 0x3C41). Fix: 0x55 joins the 0x45|0x4D RETN/RETI arm.
- Adapter extended: seeds iff1/iff2 from the case keys (`set_int_on`/`set_iff2`) and
  reports them (`int_enabled()`/`iff2()`) — they leave the not-compared list, so the
  suite verifies the IFF half of ED 55 too.
- TDD: `i8080-core/tests/sst_ed_55.rs` replays corpus cases "ED 55 0000" (iff1 1→0)
  and "ED 55 0006" (iff1 0→1); red on the old build, green after. Check
  `--op "ed 55"` → 1000/1000, 0 files fail.
- The ≡5-mod-8 siblings 6D/75/7D (all fixed below) obey the same rule (verified: 0 violations
  each over their 1000 cases).
- Follow-on (2026-12-19, suite ed 5d item): ED 5D is the same RETN-family return —
  **verified** (reference corpus `ed 5d.json`: 0 violations of pop PC / SP+=2 /
  IFF1←IFF2 over all 1000 cases; 465 have iff1 ≠ iff2). Old build fell it to the
  ED catch-all (first case "ED 5D 0000": pc 0x4425 vs golden 0x0A59, sp unmoved).
  Fix: 0x5D joins the same arm; TDD `i8080-core/tests/sst_ed_5d.rs` (corpus cases
  "ED 5D 0000"/"ED 5D 0001") red before, green after; check → 1000/1000.
- Follow-on (2026-12-19, suite ed 65 item): ED 65 is the same RETN-family return —
  **verified** (reference corpus `ed 65.json`: 0 violations of pop PC / SP+=2 /
  IFF1←IFF2 over all 1000 cases; 495 have iff1 ≠ iff2, F untouched in all 1000).
  Old build fell it to the ED catch-all (TDD "down" case observed pc 0xB6F9,
  the no-pop advance, vs golden 0x23DA). Fix: 0x65 joins the same arm; TDD
  `i8080-core/tests/sst_ed_65.rs` (corpus cases "ED 65 0000"/"ED 65 0009")
  red before, green after; check → 1000/1000.
- Follow-on (2026-12-19, suite ed 6d item): ED 6D is the same RETN-family return —
  **verified** (reference corpus `ed 6d.json`: 0 violations of pop PC / SP+=2 /
  IFF1←IFF2 over all 1000 cases; F untouched in all 1000). Old build fell it to
  the ED catch-all (first case "ED 6D 0000": pc 0x33EE vs golden 0x56B4, sp
  unmoved). Fix: 0x6D joins the same arm; TDD `i8080-core/tests/sst_ed_6d.rs`
  (corpus cases "ED 6D 0000" iff1 0→0 / "ED 6D 0002" iff1 0→1) red before,
  green after; check → 1000/1000.
- Follow-on (2026-12-19, suite ed 75 item): ED 75 is the same RETN-family return —
  **verified** (reference corpus `ed 75.json`: 0 violations of pop PC / SP+=2 /
  IFF1←IFF2 over all 1000 cases; F untouched in all 1000; 490 have iff1 ≠ iff2).
  Old build fell it to the ED catch-all (first case "ED 75 0000": pc 0x10B8,
  sp unmoved, vs golden 0x8024). Fix: 0x75 joins the same arm; TDD
  `i8080-core/tests/sst_ed_75.rs` (corpus cases "ED 75 0000" iff1 0→1 /
  "ED 75 0004" iff1 1→0) red before, green after; check → 1000/1000.
- Follow-on (2026-12-19, suite ed 7d item): ED 7D is the same RETN-family return —
  **verified** (reference corpus `ed 7d.json`: 0 violations of pop PC / SP+=2 /
  IFF1←IFF2 over all 1000 cases; F untouched in all 1000; 486 have iff1 ≠ iff2).
  Old build fell it to the ED catch-all (first case "ED 7D 0000": pc 0xAA08
  no-pop vs golden 0xC062, sp unmoved). Fix: 0x7D joins the same arm; TDD
  `i8080-core/tests/sst_ed_7d.rs` (corpus cases "ED 7D 0000" iff1 0→1 /
  "ED 7D 0003" iff1 1→0) red before, green after; check → 1000/1000.
- Follow-on (2026-12-19): reporting iff1/iff2 for every file turned the `fb`/
  `dd fb`/`fd fb` files red (the corpus pins FB as an immediate IFF-setter) —
  see [[FB Immediate EI]]; fixed, 3000/3000.

## ED B0/B1/B8/B9 — the repeat family: corpora are a dataset artifact; the product runs the hardware loop (corrected 2026-12-19, regression [ci] item)
- **verified** (reference suite, `~/.cache/openloop/sst/z80/ed b0.json` +
  ed b1/b8/b9, 4000 cases): the corpora encode the generator's ONE-iteration
  model — every case expects DE/HL ±1, BC -= 1, PC on/near the prefix,
  X/Y = pc bits 11/13 (the 3 ED B1 match cases: PC+2, X/Y = 0). M10 ruled
  this a dataset artifact ("not hardware; a correct full-run emulator can
  never pass them") — RE-CONFIRMED by the regression below.
- The (suite ed b0) item (4192454, 2026-12-19) implemented that rule in the
  core (one pass per execution, PC frozen on the prefix) and re-pinned
  z80_m10's ldi1/ldi2/ldd2/cpi1/cpd1 CRCs away from the ROM's own values.
  **ruled out** as product behavior: it is a live old-goal regression — the
  real ZEXALL ROM's group CRCs pin the hardware FULL run: `cpd<r>` wants
  134b622d, `cpi<r>` 2da42d19, `ldd<r> (1)` 94f42769, `ldi<r> (2)`
  e9ead0ae (the pre-one-pass m10 goldens match the first two exactly).
  Evidence: the pre-one-pass build (4192454~1) runs ZEXALL 67/67 OK +
  Tests complete; the one-pass build fails those 4 groups (63 OK).
- Fix (regression [ci] item, 2026-12-19): lib.rs's block-move/compare arms
  restored to the hardware loop — repeats iterate until BC wraps (BC=0 →
  65536) or a compare matches; X/Y = bits 3/1 of A+last byte (LDI/LDD) /
  (A−M)−H_new (CPI/CPD); the pre-one-pass goldens restored (z80_m10 11/11,
  z80_blockmove{,_bc0}); tests/sst_ed_b0.rs retired with its premise. The
  ed b0/b1/b8/b9 corpus files stay accepted-red (0/1000, 3/1000 — the 3
  matches are where hardware == corpus), like the ed 4c golden; the
  non-repeat corpora ed a0/a1/a8/a9 stay 4000/4000 green.
- The multi-fetch-equivalence argument ("the frozen prefix is re-fetched, so
  running programs complete block ops") does NOT hold for the exerciser's
  harness: it executes each case's instruction once and folds the state —
  one pass leaves DE/HL/BC/flags mid-block, the ROM's CRC has the full-run
  state. The BC=0 sweep self-destruct note ([[Z80doc Stall]]) stands: the
  full-run BC=0 sweep overwrites its own code (unchanged by the revert —
  the wall stalled under this model too).
- Re-verified 2026-12-19 when the loop queued "regression [suite]" (30b3710)
  asking to restore ed b0/b1/b8/b9 — **verified** at HEAD 30b3710: the item
  check is rc 1 (`FAIL ed b0 case "ED B0 0000"` — golden BC 0x98ea→0x98e9,
  PC frozen 0x2d25, X/Y = pc bits 11/13, P=1; the product runs 39146
  iterations, BC→0, P=0, X/Y = A+last-byte bits 3/1); corpus sweep: 4000/4000
  cases golden BC = initial−1, 3997/4000 X/Y = pc bits 11/13. At 579f367 the
  check passes (4000/4000, rc 0) and the only i8080-core commit in
  579f367..15808cc is this revert (cores identical 579f367 == 149eabf). The
  contradiction is proven both ways on the same core: 149eabf (one-pass)
  passes the item check but fails z04 (`ldd<r> (1)` ERROR crc
  expected:94f42769 found:8c8ba1c9, `ldi<r> (2)` expected:e9ead0ae
  found:8814ca2e, 63 OK); HEAD passes z04 (rc 0) and fails the item check.
  The generated corpus and the real ZEXALL ROM's CRCs conflict on pass count
  + X/Y + P for the same opcodes; GOAL's "everything keeps working" + the
  QA-passed M10 ruling keep the hardware loop — the item's check can never
  pass on a ROM-correct product (premise false, recorded in NOTES; the item
  stays unchecked for the loop's ruling).

## ED A2/AA/B2/BA + A3/AB/B3/BB — the block I/O family, verified + fixed 2026-12-19 ((suite ed b2) item)
- **verified** (reference suite, `~/.cache/openloop/sst/z80/ed {a2,aa,a3,ab,b2,ba,b3,bb}.json`,
  8000 cases, 0 violations under the rule): one pass per execution — the port byte
  (read at the ORIGINAL B:C for the IN family, at B-new:C for the OUT family) goes to
  /comes from (HL), HL steps, B -= 1, C is NOT written back (the generator's WZ quirk);
  base flags S/Z/N/C/H/P/X/Y from B-new and tmp2 (IN: tmp2 = data + (C±1)&0xFF, OUT:
  tmp2 = data + L-new, H = C = tmp2 > 255, P = even-parity((tmp2&7) ^ B-new), X/Y =
  B-new bits 3/5). A repeat that continues (B != 0) freezes PC on the ED prefix, takes
  X/Y = bits 11/13 of the prefix, and applies the generator's correction: C=1 and N=1 →
  PV ^= odd-parity((B-1)&7), H = (B&0x0F)==0; C=1 and N=0 → PV ^= odd-parity((B+1)&7),
  H = (B&0x0F)==0x0F; C=0 → PV ^= odd-parity(B&7), H stays 0. A repeat that terminates
  (B == 0) advances PC to prefix+2 with X/Y = 0 and the base flags.
- The rule is the SingleStepTests generator's own model (its `INI`/`IND`/`OUTI`/`OUTD`
  plus `post_IN_O_R`, the Ares-derived reference the corpus was generated from) — the
  H/P goldens that no (regs, mem, port, pc) mining rule could reproduce are exactly
  that correction; the generator source settled what mining could not.
- Fix: lib.rs's two block-I/O arms — the full loop replaced by one pass + the
  correction above (`block_io_repeat_correction`); the base `block_io_flags` formula
  was already right (it is the generator's base). Consequence for running programs:
  same multi-fetch equivalence as ED B0 — z80_ed.rs's INIR/INDR/OUTIR/OTDR tests pass
  unchanged (the harness re-steps the frozen prefix until B = 0).
- Adapter: extended — it parses the case's `"ports"` array and serves those values
  from `in_port16` (open-bus 0xFF otherwise). That port feed also closes the ED IN
  r,(C) family (ed 40/48/50/58/60/68/70/78: 8000/8000 after, previously red).
- TDD: `i8080-core/tests/sst_ed_b2.rs` replays five corpus cases ("ED B2 0000"
  continue C=1/N=0, "ED B2 0001" continue C=0, "ED B2 0007" continue C=1/N=1,
  "ED B2 004B" terminate, "ED B2 002D" C-register wrap FF→00) with the corpus's own
  values incl. the port address read; red pre-fix (4/5: full loop moved PC), green
  after. Checks: `--op "ed b2"` → 1000/1000; a2/aa/a3/ab/b3/ba/bb → 7000/7000;
  ed 40..78 (IN r,(C)) → 8000/8000.

## CB BIT b,(HL) — the WZH rule, verified + fixed 2026-12-19 ((suite cb 56) item)

- **verified** (generator source, `SingleStepTests/z80` `generation/z80_test_generator.js`,
  fetched 2026-12-19): the generator's `BIT(bit, x)` sets X/Y from the operand
  (`setXY(x)`), but the memory forms `BIT_o_irr`/`BIT_o_irr_r` then OVERWRITE
  X/Y with `setXY(readreg('WZH'))` — the WZ high byte. For a plain CB BIT b,(HL)
  WZ is never updated (the instruction does not touch the address latch), so
  X/Y = the seeded `wz`'s high-byte bits 3/5; for DD/FD CB, WZ = the effective
  address (IX/IY+d), so X/Y = that address's high-byte bits 3/5 — the old
  "plain CB uses H" split was wrong (the z80_m10 bitz80 ruling is superseded).
- **verified** over the corpora: the rule holds 8000/8000 across cb
  46/4e/56/5e/66/6e/76/7e (X/Y were the ONLY differing bits in all 6001
  pre-fix failures — S/Z/H/P/N/C always matched). Mining dead ends on the
  way: operand-bits 3/5 (~26%), H-register bits (~18%), preservation of the
  initial X/Y (~25%) — all random-looking because the real source is `wz`,
  which the first sweeps never included as a candidate; the corpus's `q` key
  is an alias of `f` (q==f in 8000/8000 finals), not an independent source.
- **fix**: the core carries a `wz: u16` field (`set_wz`; reset clears it),
  `cb_calc`'s BIT (HL) path reads `(self.wz >> 8)`, and the adapter seeds the
  case's `wz` key. TDD: `i8080-core/tests/sst_cb_56.rs` (corpus cases "CB 56
  0002" → f=0x7D, "CB 56 0000" → f=0x54; red pre-fix f=0x5D). Checks:
  `--op "cb 56"` → 1000/1000; the other seven BIT (HL) files → 7000/7000.

## SCF/CCF under a DD/FD prefix keep the old X/Y (suite fd 37 + dd 3f, 2026-12-19)
**verified** (generator source + corpus, 1000/1000): the SingleStepTests
generator's `SCF` clears X/Y to 0 only when `Q != 0 && prefix` is not
DD/FD; under a DD/FD prefix the clear is skipped and it sets
`X = (F|A) bit 3`, `Y = (F|A) bit 5` — i.e. X = oldX|A3, Y = oldY|A5 —
with C=1, N=H=0 and S/Z/PV untouched; A/AF' never swap (0x37 is SCF, not
EX AF,AF', even prefixed). Mined over `fd 37.json`: 0 violations of that
rule on all 1000 cases (incl. q=0 cases — the prefixed rule ignores Q).
Core fix: the DD/FD prefix arm handles 0x37 itself (OR-into rule).
TDD: `i8080-core/tests/sst_fd_37.rs` ("FD 37 0000" → f=0xA9,
"FD 37 0003" → f=0x4D; red pre-fix f=0xA1). Checks: `--op "fd 37"` and
`--op "dd 37"` → 1000/1000 each.

**verified** (generator source + corpus, 1000/1000, suite 37 item,
2026-12-19): the UNPREFIXED `37` rule is the same generator function —
`SCF` clears `X = Y = 0` only when `Q != 0` (the prefix check passes for
no prefix), then sets `X = (F|A) bit 3`, `Y = (F|A) bit 5`. So Q != 0 →
X/Y = A's bits 3/5 (the old daa-group ruling); Q == 0 → X = oldX|A3,
Y = oldY|A5. Mined over `37.json`: 0 violations on all 1000 cases with
the initial `q` (502 q=0). Core fix: a test-model `q: u8` field
(`set_q`, default 0 — the generator's Q never changes within a case, so
nothing else needs it), the plain 0x37 arm branches on it, and the
adapter seeds the case's `q`. TDD: `i8080-core/tests/sst_37.rs`
("37 0000" q=0 → f=0x2D X kept; "37 0008" q=120 → f=0x41 X/Y cleared to
A's bits; red pre-fix f=0x25). Checks: `--op "37"` → 1000/1000;
`dd 37`/`fd 37` regress → 1000/1000 each. Note: with the core's default
q=0 a real program's plain SCF now takes the OR-into branch — the
generator's Q models the real chip's flag-state latch, so this is the
closest available ground truth; the suite is the conformance authority.

**verified** (corpus, 1000/1000, suite dd 3f item): the same generator
skip covers CCF — under a DD/FD prefix `3F` keeps X = oldX|A3,
Y = oldY|A5 (mined over `dd 3f.json`: 0 violations of X=oldX|A3 and
Y=oldY|A5 on all 1000 cases incl. q=0), C = ~old C, H = old C, N = 0,
S/Z/PV untouched, A/AF' never swap, PC +2, r +2. Core fix: the DD/FD
prefix arm handles 0x3F itself (same OR-into rule as 0x37); the plain
unprefix `3f` file stayed red as its own item until the suite 3f item
below closed it. TDD: `i8080-core/tests/sst_dd_3f.rs`
("DD 3F 0001" → f=0x58, "DD 3F 000D" → f=0x2D; red pre-fix f=0x50).
Check: `--op "dd 3f"` → 1000/1000.

**verified** (corpus, 1000/1000, suite 3f item, 2026-12-19): the
UNPREFIXED `3f` rule is the same Q-branch as plain `37` — Q != 0 →
X/Y = A's bits 3/5; Q == 0 → X = oldX|A3, Y = oldY|A5; C = ~old C,
H = old C, N = 0, S/Z/PV untouched, A/AF' never swap. Mined over
`3f.json`: 0 violations on all 1000 cases (528 q=0). Core fix: the
plain 0x3F arm branches on `q` (mirror of the 0x37 arm; the adapter's
`set_q` seed was already in place). TDD: `i8080-core/tests/sst_3f.rs`
("3F 0001" q=0 a=0x9E f=0xFC → f=0xED Y kept; "3F 0000" q=244 →
f=0xC5 clear branch; red pre-fix f=0xCD). Check: `--op "3f"` →
1000/1000; `37`/`dd 3f`/`dd 37`/`fd 37`/`fb` regress → 1000/1000.


## Still not settable/reportable — adapter gaps, not proven product bugs
- **closed** (2026-12-19, suite ed b2 item): the block I/O family and the ED IN r,(C)
  port family were adapter gaps for lack of port data — the adapter now serves the
  case's `"ports"` array and all sixteen files pass (see the two sections above).
- **theory** (DIRECTION ruling): any remaining port-reading family would need the
  same port-feed treatment; none is known red anymore. The block family's old
  z80doc-wall status is superseded by the verified rule above — see [[Z80doc Stall]].
- **verified** (2026-12-19 update): the iff1/iff2 half of the interrupt-state gap is
  closed (adapter seeds/reports them, above), and the `i` half is closed too
  (suite ed 57 item): the adapter seeds the case's `i`/`r` (`set_i`/`set_r_reg`)
  and reports `i` back — ED 57 (LD A,I) passes 1000/1000, and ED 47/4F (LD I,A /
  LD R,A) pass 1000/1000 with it. `ED 5F` (LD A,R) — **closed** (suite ed 5f
  item): the gap was the core's R model, not the adapter. **verified** over the
  corpus (1000/1000): the generator's R is a 7-bit counter incremented per
  fetch, and LD A,R loads it post-increment (golden a = (seeded r + 2) & 0x7F
  for the 2-fetch ED 5F; ED 57's goldens carry the same final r). The core now
  increments R once per M1 fetch — `step` for the leading byte, each prefix
  arm for its sub-opcode fetch (and each repeated DD/FD prefix; DD CB = 3) —
  so ED 5F loads (r+2)&0x7F and `openloop sst --op "ed 5f"` is 1000/1000.
  RETN/RETI (ED 45/4D): the core implements them and
  iff is now seeded; the ed 55 golden corpus agrees with the RETN-family rule
  (pc←[sp] LE, sp+=2, iff1←iff2, nothing else touched) on all 1000 cases with
  0 violations (tools/sstcorpus.py --rule retn, 2026-12-19 — our build, corpus
  goldens) and the adapter runs 0/1000 mismatches on it.
- tools/sstcorpus.py (2026-12-19): the corpus rule-mining job committed —
  `python3 tools/sstcorpus.py "<op>" --rule retn [--adapter BIN]` checks the
  corpus goldens against a built-in final-state rule (or the adapter per
  case) and prints violations/first-diff fields; generator-state keys
  (i/r/ei/p/q/wz) are excluded from comparison and unreadable-ram cases print
  as skipped, never as agreement. The suite verdict stays `openloop sst`.