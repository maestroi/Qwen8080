# Z80doc stall — the post-089 freeze on the z80doc tape run

## Status (M3a-2i, e0207b4) — the 65536-copy stall is FIXED; 089 still lacks a verdict

The BC=0 -> 65536 branch in the block-move arm is gone (`let count = if
sub >= 0xB0 { u32::from(self.get_rp(0)) } else { 1 };`, lib.rs ~1063;
tests/z80_blockmove.rs: ldi_bc0_moves_one_byte green before and after,
ldir/lddr_bc0_transfers_nothing red before). 60000-frame tape run at
e0207b4: 085 LDI / 086 LDD / 087 LDIR / 088 LDDR all OK, screen ends
`089 LDIR->NOP'` with NO verdict and no 090+/Result line — the
self-destruct stall below is gone but 089 does not complete even at
60000 frames (20000-frame run showed the same screen, so it is a
stall, not slowness). The residual is the next rung's cause: the r2h
item's sim-diff method, the data[0..1] push-group capture suspect
(NOTES 2026-12-18). verify OK, sp01/sp02 PASS at e0207b4.

The 20000-frame headless run of `fixtures/z80test/z80test-1.2a/z80doc.tap`
(Patrik Rak's z80doc suite) garbles from frame ~17975 and never shows
`Result: all tests passed.` — the visible blocker behind M3a-2c and the
regression [ci] line. This article records what is established about it.

## The stall itself — verified

- From frame ~17975, PC alternates `0x8333`/`0x8335` permanently; `f=0xe1`
  (Z=1), `sp=0xc000`, BC increments ~0x444/frame. The bytes at 0x8333 are
  `c0 03 c3 33 83` = RET NZ / INC BC / JP 0x8333.
- Test 089 `.ldir_nop` (tests.asm): vec1 = `ed b0` (LDIR), `bc=0x0000`,
  `de=self+1` (=0x8330, test.opcode+1), `hl=mem` (=0x880c, data.mem).
  LDIR with BC=0 runs 65536 iterations: dest[X] = src[X+0x4DC] — the whole
  memory shifts by 0x4DC bytes. Verified byte-consistent against probe dumps
  (e.g. post-copy 0x8333 ← pre-copy 0x880F = `c0`, the .sp high byte;
  0x8334-0x8337 ← the `.jump` stub `03 c3 33 83` = `inc bc; jp test.continue`).
- The test self-corrupts: `.continue` (0x8333) is overwritten by `.sp`-high +
  `.jump` bytes. This corruption is deterministic and hardware-faithful.

## Why the corrupted .continue cannot continue — verified

- Z=1: RET NZ falls through → INC BC → JP 0x8333 → loop. **INC rr (opcode 03)
  affects NO flags** (Z80 manual), so Z stays 1 forever — infinite loop, no
  exit even when BC wraps through 0.
- Z=0: RET NZ taken → pops `[0xc000]` = **0x0000** → PC=0x0000 → ROM reset
  (`f3 af 11 ff ff c3 cb 11` = DI; XOR A; LD DE,0FFFF; JP 0x11CB) → the suite
  dies silently, no Result line. `[0xc000]` is 0 because pre-copy 0xC4DC is
  all-zero and nothing in the suite's history writes ≥0xC000 (every test sets
  SP=0xc000 and stacks grow down from it; probe-verified all-zero before and
  after the copy).
- Conclusion: on real hardware the correct run cannot reach the corrupted
  `.continue` with either flag value. The correct **final pass must not
  self-destruct** — its registers/opcode must differ from what this emulator
  produces (a small BC≠0 copy that misses 0x8333, a transformed opcode, or
  different DE/HL).

## The divergence — theory (next step recorded)

- The final pass's opcode+data = `vector ^ counter ^ countmask ^ shifter`
  (idea.asm `.loop` combinator + `combine` macro). Vec layout (testmacros.asm
  `vec`): `[op1..op4, f, a, bc, de, hl, ix, iy, mem, sp]` (20 bytes = vecsize);
  the 3 `vec` lines of a test feed vector, counter and countmask; the shifter
  area is cleared, and `shiftmask` is borrowed from the NEXT test's vec1.
- `.countloop` decrements the first nonzero counter byte (masked by countmask)
  and re-runs `.loop`; the shifter (`.maskptr`/`.valptr`) advances when the
  counter exhausts; `.exit` ends the test. The final pass is the schedule's
  last state — hand-derivation is infeasible (the shifter evolves per pass;
  observed final-pass `a=0xa3 = 0xaa^0x09^…` with shifter-evolved `f=0xe1`,
  `.mem=0x0009` → padding `00 00` = NOP NOP at 0x8331-2, Z untouched).
- Next step (= r2e's recorded one): model the harness in Python from the
  fixture's vec data; compute the correct final state for 089 from the doc
  CRC 0xef3c3c61 (CRC-32 reflected over the 16 data bytes
  af,bc,de,hl,ix,iy,mem,sp; ix=dd88, iy=fd77, sp=c000, mem=0009 fixed);
  diff against an emulator trace of test 089; find the diverging instruction.
  Candidates: flag semantics of dec/and/or/add/neg/xor/cp/djnz in the
  schedule loops. NOTE: sst's ed-4c/a7-class goldens are accepted-red and
  cannot arbitrate the NEG family.

## Ruled out

- "LDIR flag variant" (PV/N after BC=0): the flags line in tests.asm describes
  the allflags variant's expectation, not the post-LDIR state; the stall is
  not reachable by fixing LDIR flags alone (the escape analysis above is
  flag-value-independent: both Z values die).
- A pre-copy memory divergence at 0xC4DC: probe shows 0xC4DC all-zero before
  the copy — `[0xc000]` is 0 in any faithful run; RET-to-ROM is the only Z=0
  outcome.
- The DD/FD CB rm≠6 fix (landed f06fc5b/0aefa9c): the stall signature is
  identical before and after it (NOTES handoff) — separate cause.
- Screen-burst sources: f17000 burst = 087 LDIR vec3 (de≈0x4100, from ROM
  bytes); f17976 burst = 089's full copy (n=4422 from 0x4002) — expected
  garble, not the blocker.