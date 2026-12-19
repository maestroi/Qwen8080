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

## ED B0/B1/B8/B9 — the repeat family, verified + fixed 2026-12-19 ((suite ed b0) item)
- **verified** (reference suite, `~/.cache/openloop/sst/z80/ed b0.json` +
  ed b1/b8/b9, 4000 cases, 0 violations under the rule): a repeat executes
  ONE pass per execution (DE/HL step by one, BC -= 1, the byte moved/copied);
  while it continues (BC != 0 after the decrement; no match for compares) PC
  stays on the ED prefix and X/Y = bit 11 / bit 13 of the PC; a match
  terminates a compare repeat (PC+2, X/Y = 0 — the 3 ED B1 match cases). A
  BC=0 end of a move and a BC=0 end of a compare never appear in the corpora
  (the model's BC=0 LDDR case wraps to 0xFFFF and continues).
- Mining trail: the golden's single-pass deltas were uniform, but X/Y matched
  no rule of (A, M) — bits 3/1 of A+M (the hardware/LDI rule) fit ~50%, and
  (A, M, F_in) was consistent only because 1000 random samples rarely collide.
  The rule fell to a per-register bit correlation: X = pc bit 11, Y = pc bit 13
  (1000/1000 on b0/b8/b9; the 3 b1 match cases are (0,0) = the ~Z mask).
  The LDI/LDD/CPI/CPD corpora (ed a0/a1/a8/a9) keep the hardware X/Y (bits 3/1
  of A+byte / r-H) — 4000/4000 before and after the fix.
- Fix: lib.rs's block-move arms — repeats do one pass; PC frozen on the prefix
  while continuing (X/Y from the PC bits); LDI/LDD untouched. Consequence for
  running programs: the frozen prefix is re-fetched, so block ops complete
  across fetches with the hardware's final state (multi-fetch equivalence —
  z80_ed.rs's LDIR/LDDR/CPIR/CPDR tests and z80_mini.rs pass unchanged), EXCEPT
  a BC=0 sweep self-destructs when it overwrites its own code around pass
  ~0xE000 ([[Z80doc Stall]] override note).
- Adapter: no change needed (the compared surface already covers everything
  the rule touches).
- TDD: `i8080-core/tests/sst_ed_b0.rs` replays corpus cases "ED B0 0000" /
  "ED B0 0001" (continue: PC frozen, BC -= 1, X/Y = pc bits) and "ED B1 026F"
  (match: PC+2, X/Y = 0) with the corpus's own values; red pre-fix (pc 0x2D27
  vs 0x2D25, BC 0, DE 0xF43E), green after. Check `--op "ed b0"` → 1000/1000;
  b1/b8/b9 → 1000/1000 each.
- Project tests re-pinned to the new rule (the suite is outside truth):
  z80_blockmove.rs / z80_blockmove_bc0.rs (single-pass assertions, PC frozen);
  z80_m10.rs's ldi1/ldi2/ldd2/cpi1/cpd1 groups dropped their repeat inc-bit
  (byte 1, 0x10) and re-chained their CRCs — verified invariant under the old
  and the new build (the non-repeat cases are unchanged), so the ZEXALL
  goldens stay hardware-faithful for what they cover.

## Still not settable/reportable — adapter gaps, not proven product bugs
- **theory** (DIRECTION ruling): the port families (`ED IN` 40/48/…/78: the bus
  supplies no port data, `ports` not reported) fail for this class of reason; the
  adapter would need a port-feed. The block family (ED a2/aa/b0-bb) sits behind the
  z80doc wall ruling — see [[Z80doc Stall]].
- **verified** (2026-12-19 update): the iff1/iff2 half of the interrupt-state gap is
  closed (adapter seeds/reports them, above). `ED 57/5F` (LD A,I / LD A,R) remain
  unverifiable: `i`/`r` are neither settable via RegState nor reported (and their
  P/V = IFF2, `p` not reported). RETN/RETI (ED 45/4D): the core implements them and
  iff is now seeded, but their red counts were not re-run this increment — unverified.