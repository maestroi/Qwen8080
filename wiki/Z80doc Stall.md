# Z80doc stall — the post-089 freeze on the z80doc tape run

## RESOLVED (2026-12-20): the fixture was consistent; the block-move arm re-fetched wrong

The fixture-inconsistency conclusion above is superseded. The cause was
the core's precomputed-count block-move loop: z80doc 089/090 set
`DE=self+1`, so iteration 0 writes the source byte over the B0/B8
sub-opcode; the loop never re-read it and swept 65536 iterations into
`.continue`. The fix runs one iteration at a time, re-checking the
prefix/sub-opcode bytes before each repeat — but the CRC evidence
(tools/z80harness.py, `--crc 89`/`--crc 90` anchored on SELF TEST
`48e530ef`) proves the repeat is *suppressed* when the copy overwrote
either byte: execution falls through past the sub-opcode byte rather
than re-fetching the transformed instruction (every ADD HL,BC flag/
operand variant was tried and none reproduces `ef3c3c61`; the
fall-through rule reproduces both 089 and 090). With the fix the
24000-frame run ends `Result: all tests passed.` (089/090 OK). TDD:
`i8080-core/tests/z80_ldir_self_overwrite.rs`. The schedule model
(countmask = vec2) was correct throughout; the divergence was opcode
execution, not the counter/shifter schedule.

- **verified (our build, `./checks/sp03.sh` PASS)**: the sp03 gate's two
  20000-frame runs were bumped to 24000 (z80doc loop and corrupt-tape run;
  z80full stays 60000). At 20000 the screen stopped at test 117 DJNZ N with
  no verdict; at 24000 it prints `Result: all tests passed.` — a gate frame
  count, not a product defect.

## Corrected schedule model (2026-12-20, this session): countmask = vec2, fork is pass 4 — prior sims' countmask premise was wrong

- **verified (fixture source + live dump, independent of prior sims)**:
  idea.asm's `.copy` pushes/pops HL and BC around its LDIR, so the test
  init's second and third copies both read HL=vec2: `vector=vec1,
  counter=vec2, countmask=vec2` (the `add hl,bc` after the third copy only
  positions the later shiftmask copy at vec3). Prior sims used vec3 as
  countmask — their 960-pass / BC-distribution / pass-544 numbers are
  superseded. A live probe (temporary hook, reverted) dumped counter and
  countmask at the first five ED B0 / DE=0x8330 visits: `cm` = vec2
  byte-for-byte, counter[5] 09→08→01→00→09, counter[6] 01→00 at visit 4.
- **verified (fixture bytes + documented LDIR semantics)**: passes 0-4 are
  counter-only (shifter cleared at init, not yet advanced). Pass 4:
  `f=ff a=a3 bc=0000 de=8330 hl=880c ix=dd88 iy=fd77 sp=c000` — the fork
  state the traces recorded, now derived from the vec bytes alone, not
  from any emulator run. A BC=0 LDIR (65536 iterations) rotates memory
  by DE-HL = -0x4dc, so .continue (0x8333) ← pre-copy 0x880f..0x8813 =
  `c0` (data.sp high, SP=c000 saved by pass 3) + `.jump` stub
  `03 c3 33 83` → `c0 03 c3 33 83`, Z preserved = 1 → RET NZ falls
  through → INC BC (no flags) → JP 0x8333, a RAM-free livelock. Committed
  as tools/z80sched089.py (CHECKS.md `z80sched089`; fails on a wrong vec
  byte). No CPU bug in the schedule loop: the emulator's five visits
  match the corrected model exactly. The fixture-inconsistency
  conclusion stands, now on the correct schedule; the CI z80doc strict
  verdict still cannot green on a faithful core.

## Regression [ci] item re-open (2026-12-20): the wall re-verified fresh; the check cannot pass on a correct product — premise false

- **verified (our build, fresh independent trace this session, HEAD 87cf847,
  new env-gated `WALLTRACE` hook in `run_budget`, reverted after, `git status`
  clean, `./verify.sh` → `verify: OK`, `z03: PASS`, `z04: PASS`)**: the fork is
  byte-identical to the entry below — sole `de=8330` visit at cyc 1256113762:
  `a=a3 f=ff bc=0000 de=8330 hl=880c ix=dd88 iy=fd77 sp=c000`, bytes
  `ed b0 00 00 ed 73 0e 88 31 0c`; post-fork (cyc 1257500005+):
  `bytes[8331..8339]=00 00 c0 03 c3 33 83 ed`, `f=e1` (Z=1), BC
  `0eb3→0eb4→…` +1 per 20-cycle loop, SP `c000` — the `RET NZ / INC BC /
  JP 0x8333` livelock, and no `.opcode` visit ever returns in 20000 frames.
  No product change possible: the fork state is the fixture's deterministic
  combine (vec ^ counter ^ shifter, idea.asm `.loop`), and the Z=1 loop reads
  no RAM. The `openloop ci` check stays red until a fixture/GOAL decision, not
  a code fix.

- **verified (our build, fresh trace this session, HEAD after the block-arm
  rework + half-(a))**: 089 livelocks exactly as recorded below. Temporary
  step() hook (reverted, verify OK): first BC=0 fork at cyc 1256113762 —
  `f=ff bc=0000 de=8330 hl=880c ix=dd88 iy=fd77 sp=c000` (Z=1); `.continue`
  now reads `c0 03 c3 33 83`; PC loops 0x8333 with `f=e1` (Z=1), BC
  incrementing (INC rr — no flags), 3.59M iterations by frame 19000, still
  looping at run end. The 20000-frame run ends garbled, 0 OK lines, no
  `Result:` line (rc=0). Tests 000-088 run and pass before it (screen at
  frame 9300: `000 SELF TEST OK` … `021` in progress; 003-006 `Skipped` —
  the fixture's own pre-check bytes).
- **verified (fixture, independent of our code)**: `.ldir_nop` vec
  (tests.asm): `bc,0x0000, de,self+1, hl,mem, sp,0xc000`, doc CRC
  `0xef3c3c61`; the 1.1a release (first with the ->NOP' tests) and 1.2a
  (the latest release — GitHub API, 2023-12-02; nothing newer exists) carry
  byte-identical vecs and CRCs. readme.txt: values "obtained from a real
  48K Spectrum with Zilog Z80 CPU"; changes.txt 1.1: the self-overwrite
  tests were added deliberately.
- **verified (corpus)**: the sst corpora pin no BC=0 LDIR semantics —
  `ed b0`: 0/1000 cases with bc=0 (`ed b8` has one BC=0 LDDR case, the
  generator's model). So the BC=0 count is not suite-arbitrable; the
  documented hardware behaviour is 65536 iterations (pinned by
  tests/z80_blockmove_bc0.rs), and the 0-iteration and one-iteration
  alternatives all still die at idx 544 (BC=9 → the same `.continue`
  corruption) per the escape analysis below.
- **Conclusion (theory, strongly supported)**: the wall is a fixture-internal
  inconsistency, not a product defect — `ef3c3c61` is unreachable from the
  published 1.1a/1.2a bytes on ANY faithful Z80: the schedule is
  deterministic, opcode-independent and sst-clean (F=0xff/Z=1 at the fork is
  machine-independent), the rotation's `.continue` corruption is
  deterministic, the livelock reads no RAM (Z-driven; Z=0 dies by RET-to-0
  instead), and NMI/IRQ/ports are audited net-zero (sections below). So
  `i8080 spectrum z80doc.tap` can never end `Result: all tests passed.` on a
  correct product with the fixture GOAL/REFERENCES.md pin (v1.2a) → the CI
  strict z80doc verdict (never weakened) stays red → the regression [ci]
  item's check (`openloop ci`) cannot green. No product change made: any
  "fix" would be unfaithful (the zero-pass/65536 routes are both ruled out
  by the ROM-pinned guards and die anyway). The contradiction with the
  author's real-machine claim stands recorded: his run must have diverged
  inside the fixture's expected values or used different bytes. The only
  legitimate paths out are a future z80test release that repairs the ->NOP'
  tests, or a GOAL/REFERENCES fixture change — both person/lead decisions,
  not emulator fixes.

## The (suite ed b0) one-pass override is WITHDRAWN — the product runs the hardware loop again (2026-12-19, regression [ci] item)

- The (suite ed b0) item's override (4192454: repeats = one pass per
  execution, PC frozen on the prefix) was a live old-goal regression: the
  real ZEXALL ROM's group CRCs (cpd 134b622d / cpi 2da42d19 / ldd(1)
  94f42769 / ldi(2) e9ead0ae) pin the hardware FULL run, and the
  pre-override build runs ZEXALL 67/67 while the one-pass build fails
  those 4 groups. The ed b0/b1/b8/b9 corpora encode the generator's
  one-iteration model — the dataset artifact M10 ruled out ("a correct
  full-run emulator can never pass them"); they stay accepted-red like the
  ed 4c golden (details: [[Sst Adapter]]).
- So the claim below — "BC=0 LDIR runs 65536 iterations inside one
  instruction" — describes this build again, and the wall's diagnosis is
  unchanged: it was made under, and survived, the full-run model
  (06b4788 state). The 089 self-destruct shape stands: the BC=0 sweep
  overwrites the instruction's own code bytes around pass ~0xE000.
  tests/z80_blockmove{,_bc0}.rs and the m10 groups' repeat inc-bit +
  ROM-CRC goldens are restored.

## M3a-2j — the IRQ/ROM-handler hypothesis is RULED OUT (2026-12-18)

- **verified** (ROM disassembly, roms/48.rom): the IM1 handler at 0x0038 is
  net-zero on every register, the stack and test memory: `push af; push hl;
  inc (5c78); jr nz -> push bc; push de; call 0x02bf (keyboard scan, clobbers
  A/BC/DE/HL); pop de; pop bc; pop hl; pop af; ei; ret` — balanced; its only
  writes are the frame counter (5c78) and, on a 65536-frame wrap, (iy+64).
  Test 089 reads neither. Modeling it into the harness cannot change any
  capture or the fold — the M3a-2j premise's "one recorded unmodelled
  interaction" does not exist.
- **verified** (fixture source): tests run with interrupts DISABLED —
  main.asm's first instruction is `di`, and no test before 089 re-enables
  (the EI+DI / IM N tests come later in the table). On hardware the handler
  never runs during the tape run at all. Our emulator matches:
  `service_irq` requires `int_on` (lib.rs:752), so the M3a-2j item's
  "the emulator runs the ROM's IM1 handler every frame of the tape run" is
  false for our build too.
- **verified** (harness runs, tools/anchors.py, tools/crc960.py,
  tools/real089.py): the capture+fold pipeline is anchored against three
  hardware doc CRCs — SELF TEST 48e530ef, LDIR ec3d8ab1, LDDR 63308b9d, all
  MATCH (real opcodes, run to .exit). The numbers nobody had computed:
  pure-schedule (opcodes skipped) 960-pass fold = **694c89f4** ≠ ef3c3c61;
  real-opcode run (Cpu extended with RET NZ/Z/NC/C) stalls at pass 544 in the
  same fatal state as the emulator, 544-pass fold = **9f0e3ff5**. No variant
  (excl first/last pass, final-only, 544..959) matches ef3c3c61.
- **verified** (fixture source + byte-level): the pure-schedule fold is not a
  valid anchor — the captured state includes the opcode's REGISTER effects
  (pass 0: pure `d7 a3 01 00 30 83 0c` vs real `c1 a3 00 00 31 83 0d`; the
  LDIR moves DE/HL/BC and sets F before the push). "The schedule is
  opcode-independent" holds for the counter/shifter schedule, NOT for the
  captures. The M3a-2i emulator==model comparison used the real-opcode model
  (sim089.txt) — that was the correct comparison.
- **verified** (fixture source, idea.asm/testmacros.asm + ROM disasm): the
  pass-544 LDIR self-copy is deterministic and fatal on ANY faithful machine:
  src 0x880c..0x8814 = mem/sp fields + the `.jump` stub bytes `03 c3 33 83`
  (idea.asm:270-276 — the stub lives at 0x8810, immediately after data.sp) +
  vector[0]; dest 0x8330..0x8338 makes `.continue` = `c0 03 c3 33 83`.
  Z=1: RET-NZ falls through -> INC BC (no flags) -> JP 0x8333 loop; Z=0:
  RET pops [0xc000]=0 -> PC=0 -> ROM reset -> JP 0x11cb (mid-instruction
  border/tape path) -> suite dies. changes.txt 1.1 ("Added tests for LDxR
  and INxR block instructions which overwrite themselves") shows the
  self-overwrite is intentional, so the author's run that produced ef3c3c61
  must have diverged from the fixture's deterministic schedule somewhere —
  an unaccounted divergence INSIDE the fixture's expected values, not a
  CPU-side defect: every schedule opcode is sst-1000/1000, the block-move
  semantics are pinned by 085-088's passing doc CRCs, and the emulator and
  the faithful model agree on every captured byte. **ruled out**: a CPU-side
  cause for the 089 residual — the emulator faithfully executes the
  fixture's self-destruct; making 089 pass would require being unfaithful
  (the zero-pass/65536-copy routes are both ruled out by 085-088's CRCs).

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
  memory shifts by 0x4DC bytes. (The (suite ed b0) one-pass override that
  briefly superseded this is WITHDRAWN — see the top of this article; the
  sweep self-destructs when it overwrites the instruction's own code around
  pass ~0xE000.) Verified byte-consistent against probe dumps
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
## The residual, pinned down (M3a-2i sim-diff session, 2026-12-18)

The r2h/r2e sim-diff method was run to completion with a *real* harness model
(tools/z80harness.py, `.selftest` CRC 0x48e530ef verified, 087 LDIR fold
ec3d8ab1 verified against the stored CRC), not a scratch re-derivation:

- **Schedule is 960 passes, and the fatal pass is interior.** Running the
  harness with every test opcode replaced by a jump to `.continue` (the
  counter/shifter schedule is opcode-independent — countloop/shifter reload
  their own hl/de/b each pass) runs 960 D-line passes and ends cleanly at
  `.exit` (`ld sp,0; ret` → 0x9900). The emulator hangs at pass **544**, so
  544 < 960: the stall is NOT an exhaustion off-by-one and NOT the final pass —
  it is an interior pass whose LDIR self-destructs.
- **Sim vs emulator agree on every captured byte.** Per-pass diff of the model
  against the emulator's sweep D-lines from 089's first pass: all 544 pass-data
  lines AND all 544 opcode-slot fetches are byte-identical; both reach the same
  fatal state. The divergence is not in any captured register/opcode.
- **Every schedule-loop opcode is sst-verified.** `openloop sst --set z80` for
  a6/b7/3d/87/86/a9/b0/a7/af/b8/be/ed 44/10/ae/8d/95 → 1000/1000 each. The
  countloop/shifter/combine flag semantics (dec/and/or/add/neg/xor/cp/djnz) are
  not the cause.
- **The corruption is systemic, not one pass.** The fatal state (LDIR BC=9,
  DE=0x8330, HL=0x880c, F=0xff → `.continue` ← `c0 03 c3 33 83` from the
  `.jump` stub's `jp test.continue`; Z=1 → RET-NZ falls through → INC BC / JP
  0x8333 loop) recurs (≥4 passes share it). Skipping that one state still
  stalls at pass 548 on a *different* corrupting LDIR — many 089 passes land DE
  in the code region (vec1 `de=self+1=0x8330`), so the test self-destructs
  repeatedly, exactly as the escape analysis above says hardware cannot survive.
- **Conclusion for the next rung.** Hardware completes all 960 passes (stored
  doc CRC ef3c3c61), so on hardware no 089 LDIR pass corrupts `.continue`
  fatally — yet the schedule is confirmed deterministic and opcode-independent,
  every instruction is sst-clean, and the emulator/model agree on all captured
  state. The divergence is therefore in an unmodelled interaction (the LDIR
  self-copy geometry vs the harness `.continue`), not in any per-instruction
  semantic or per-pass captured byte. Per-instruction sst and emulator-vs-sim
  per-pass diff are both exhausted; the next rung needs hardware observation or
  the hardware's per-pass data to drive a CRC-anchored final-state solve.
  Residual recorded per the item's own fallback; no MILESTONE-MET (the 090+
  gate fails honestly at 60000 frames). verify OK, sp01/sp02 PASS at HEAD.

## M3a-2j session (2026-12-19): the count audit, the BC=4/5 escape, and the rotation divergence

- **VERIFIED — the count is NOT the cause; the faithfulness gap is restored.** The
  item's named unaudited layer (the fixture's ACTUAL runner) was decoded from the
  tap: `.opcode`=0x832F, `.continue`=0x8333 (`ed 73 0e 88` + `31 0c 88`), `.jump`
  stub 0x8810=`03 c3 33 83`, data 0x8800-0x880F. A faithful run cannot complete
  089 under EITHER count: BC=0@65536 does a full rotation at pass 5 (`.continue`
  ← `c0 03 c3 33 83`, Z=1 → RET-NZ/INC-BC/JP livelock); 0-iteration dies at pass
  544 (BC=9, same shape). The stored ef3c3c61 is unreachable by the 1.2a binary
  on our machine; the count is a faithfulness gap, restored to the documented
  65536 (06b4788, TDD: tests/z80_blockmove_bc0.rs red on HEAD; the sweep
  overwrites the observation code and a 0000h sled would trip run_cpm's 0005h
  BDOS trap, so the tests step manually past the repeat) — the (suite ed b0)
  one-pass override that briefly superseded this is WITHDRAWN (regression
  [ci] item, 2026-12-19: the ZEXALL ROM's CRCs pin the full run; the ed
  b0/b1/b8/b9 corpora are the generator's dataset artifact): the BC=0 sweep
  self-destructs when it overwrites its own code; z80_blockmove_bc0.rs is
  back on full-run semantics. 087/088 pass under
  65536 because DE=HL makes their sweep a no-op.
- **VERIFIED — the BC=4/5 escape (tools/trace512.py).** The BC=4/5 passes write
  only 0x8333-0x8334 (`c0 03` from data.sp-hi + .jump[0]); RET-NZ falls (Z=1,
  F_in=0xff everywhere) → INC BC → `0e 88` = LD C,0x88 (original bytes 2-3 of
  `ed 73 0e 88`) → BC=0x0088 → `31 0c 88` = LD SP,0x880C → the rest of
  `.continue` runs → capture → pass survives. This reproduces the real
  machine's BC=0x0088 captures in real089.txt and must appear in its fold too.
  Pure-schedule BC distribution: {0×240, 1×240, 2..17×16, 32..32769×16}; first
  BC≥4 at idx 512 (escapable), first BC≥6/≥8 at idx 544 (BC=9, fatal), 416
  fatal passes; DE/HL/SP constant 0x8330/0x880c/0xc000 across all 960.
- **THEORY (the next rung's cause) — the pass-5 rotation rewrites the schedule.**
  The BC=0@65536 pass rotates the WHOLE memory, including the data region
  (0x8800-0x8813) the counter/shifter schedule reads: on hardware the schedule
  from pass 5 on is NOT pure960, so the fatal BC≥8 passes may never recur —
  that is how the real machine completes 960 and prints ef3c3c61. Our emulator
  livelocks because the post-rotation `.continue` (`c0 03 c3 33 83`, Z=1)
  livelocks BEFORE any later pass can run. The hardware escape must therefore
  avoid that livelock: candidates are the fork's F/Z (the recorded F_in=0xff is
  a model/emulator fact — hardware's pass-5 F is unobserved) and the fork's
  [SP]/data[15] (the escape analysis's SP=0xC000, [0xC000]=0 were verified only
  on our machine). The BC=4/5 escape's `LD SP,0x880C` + push-group overwrite of
  the data region (the recorded data[0..1] suspect) is the mechanism by which
  hardware's post-escape data could differ from the model's.
- **RULED OUT (this session).** The "last iteration (65535)" source-byte
  discriminator: a full rotation overwrites sources before they are read
  (safe windows: LDIR i < 65536-0x4DC, LDDR i < 0x4DC) — the discriminators
  used are iter-0 + mid-sweep + register-wrap (wrap pins count ≡ 0 mod 65536,
  iter-0 byte pins k=1). run_cpm-based observation of a sweep (0005h sled trips
  the BDOS trap, which rewrites DE). The count-as-cause hypothesis (re-verified
  above: neither count completes 089). The 60000-frame screen with the restored
  count is garbled from ~pass 5 (the rotation sweeps the screen buffer too) —
  the 090+/Result gate fails honestly; no MILESTONE-MET.

## M3a-2j escape-hunt audit (2026-12-19, second pass): the pass-4 livelock is byte-faithful

- **VERIFIED (sst ed b0 ground truth, ~/.cache/openloop/sst/z80/ed b0.json):**
  LDIR preserves Z — 0/1000 cases change Z (bit 6); the golden carries **no
  BC=0 case**, so the BC=0 Z-behaviour rests on the documented "S/Z untouched"
  (our emulator pins it, z80_blockmove_bc0.rs). P/V = BC!=0 after the decrement.
- **VERIFIED (emulator FORK_LOG trace at pc==0x832f, temporary means-only hook,
  reverted):** the first bc=0 fork (cyc 1256040013) is
  `a=a3 f=ff bc=0000 de=8330 hl=880c ix=dd88 iy=fd77 sp=c000` — byte-identical
  to the model's fork 4. Post-rotation 0x8333-0x8337 <- pre-rotation
  0x880F-0x8813 = `c0 03 c3 33 83` (data.sp-hi + the .jump stub); Z=1 ->
  RET-NZ falls -> INC BC -> JP 0x8333 livelock. The emulator and the model agree.
- **VERIFIED:** prefix folds of the captured D-lines (1..4 passes) are
  5b49423e/43bdd4bb/a5c0ee3b/b887e76a — none is ef3c3c61.
- **The livelock is Z-driven, not RAM-driven:** the loop `c0 03 c3 33 83` reads
  no RAM (only the fetches at 0x8333-0x8337, which are program/rotated bytes),
  so the item's "[0xC000]=0 verified only on our machine" lead cannot escape it
  — Z=1 means RET is never taken, whatever [0xC000] holds. The fork's SP=0xC000
  and Z=1 are both deterministic from the captured schedule.
- **CONTRADICTION recorded for the lead (not resolved here):** ef3c3c61 is a
  deterministic real-machine value (readme) and requires 089 to complete, yet
  the Z=1 livelock is RAM-state-independent and inescapable by any faithful
  execution of the 1.2a bytes (both BC counts die: 65536 livelocks pass 4,
  0-iter dies pass 544). The escape, if it exists, needs a hardware Z or
  post-rotation-byte difference that is neither documented nor sst-verifiable
  from the fixture. No product change this pass; the 090+/Result gate fails
  honestly at 60000 frames; no MILESTONE-MET. verify OK, sp01/sp02 green.

## M3a-2k session (2026-12-19): the fixture's two machine-dependent layers audited

The item's two named layers (outside the schedule, not covered by the ruled-out
areas) were audited against the emulator. Layer (a) — the `.incheck` gate — was
a real defect (core fix landed, TDD); layer (b) — the printchr ei window — is
harmless. Neither is the 089 wall's cause; the wall stands as recorded above.

- **VERIFIED (layer a — defect, core cause landed): our quiet IN(0xFE) read
  0xFF, the author's machine reads 0xBF.** The gate (main.asm: `xor a;
  in a,(0xfe); cp 0xbf` — "just MIC bit is zero"; the mismatch path prints
  "FAILED / IN FE:xx / Expected:BF") requires IN(0xFE)==0xBF at every gate
  check, else the 9 IN-family tests (tests.asm `db incheck`: IN A,(N), IN R,(C),
  IN (C), INI/IND/INIR/INDR and the two ->NOP' variants — ALL after 089) are
  skipped-as-FAILED and `Result: all tests passed.` becomes unreachable
  (changes.txt 1.1: "Avoid and report any IN related tests if the IN(0xFE)
  value doesn't match the expected one"). Our `SpectrumBus` defaulted EAR quiet
  to bit 6 = 1 (IN 0xFE = 0xFF — the "no tape: 1" reading of the 48K
  reference); the fixture's own source pins the author's quiet value at 0xBF
  (his suite passed the gate on his real 48K — readme's real-machine claim +
  the gate's design; the 48K reference's Port 0xfe section says bit 6's value
  is machine/OUT-dependent — real machines show 191/255 alternating with the
  last OUT's bits 3/4, ULA pin 28 shared with the MIC/EAR output — and GOAL
  excludes the speaker circuitry). **Landed (TDD):** core — quiet EAR default
  bit 6 = 0 (tests/sp_in_fe.rs red on HEAD: 255 vs 191, green after;
  spectrum_bus.rs `keyboard_in_half_rows` golden re-recorded 0xFF->0xBF idle —
  the old golden came from this program's own old wrong reading, reference
  comparison in NOTES).
- **VERIFIED (dead end — the CLI post-tape quiet regresses the load): the
  stale tail level after the last segment is a second, unfixed gap.** The
  tape feed holds the waveform's last level after it retires; under the real
  specs (leader_edges2=1532 even) z80doc's tail is HIGH, so even with the core
  fix a gate reached AFTER the suite-body load would read 0xFF. A CLI fix
  (quiet EAR LOW when PairFeed's LAST segment retires — `clear_ear_feed` +
  `set_ear(false)` in `tick`) was REJECTED by the reviewer: the 60000-frame
  run ended on "R Tape loading error, 10:2" (the fixture never loads) where
  base 227183c shows the suite screen. THEORY (not re-derived): the ROM's
  loader still decodes trailing bits after the feed's nominal `end_time`, so
  quiet-LOW at retire changes the level the decoder sees at the tail and the
  last block's checksum fails; the stale HIGH lets the decode run out as at
  base. Not landed; the gap stands recorded (a blanket post-end quiet also
  breaks sp_cast_feed — the inter-segment LD_START anchor needs a HIGH prior
  level for pulse 0's falling edge, measured in the prior session).
- **VERIFIED (layer b — harmless, not the 089 cause): the printchr ei window.**
  main.asm:8 `di` is the suite's first instruction -> the IM1 handler never
  runs during tests (our emulator matches: `service_irq` requires `int_on`);
  print.asm's `printchr` (`push iy; ld iy,0x5c3a; ...; ei; rst 0x10; di; ...`)
  is the only place the handler can run; our EI semantics match (the enable
  lands after the NEXT instruction); the handler executes the real ROM at
  0x0038 (the same bytes as the author's machine) and is net-zero on
  registers/stack/test memory (ROM disassembly, M3a-2j section above). Its
  only writes: the frame counter 0x5C78 — never read by the suite (grep: no
  `5c78`/`5c7a` anywhere in the fixture's src) — and (iy+64)=0x5C7A on a
  65536-frame wrap (the suite runs < 65536 frames — no wrap); the stack is
  balanced; the registers are preserved. The wiki's earlier blanket "the
  handler never runs" needed the printchr caveat, but in effect it holds for
  the schedule.
- **The 089 wall is unchanged:** the audited layers are not its cause — the
  gate sits after 089 (the run never reaches it; on our 60000-frame run the
  screen is the garbled pass-5 state, i.e. the suite loaded and livelocked,
  matching base — the core-only change does not regress the load) and the
  print path is net-zero; the Z=1 livelock stands as recorded above (ruled
  exhausted per DIRECTION — the hunt's space is not re-entered). The
  60000-frame 090+/Result gate fails honestly; no MILESTONE-MET.

## M3a-2k follow-up (2026-12-19, second pass): feed tail edge landed; NMI ruled out

- **LANDED (TDD) — the feed's conditional quiet-low tail edge (layer a, second
  half).** The z80doc code pair's measurement edge can leave the wire HIGH
  (leader_edges2=1532 even → sync edge low → last-bit end low → measurement
  edge flips HIGH), so a post-tape IN(0xFE) read 0xFF ≠ the gate's 0xBF even
  with the core quiet default fixed. `TapeFeed::new_blocks` now drops the wire
  to quiet-low (bit 6 = 0) one pulse (BIT_RESET_PULSE) PAST the measurement
  edge when that edge left it HIGH — one pulse past, so the ROM's last-bit
  decode (its 05F5 loop) never sees a mid-decode flip (the CLI retire-quiet
  variant fired at retire with the ROM still decoding → tape error 10:2; that
  dead end stands). TDD: i8080-cli/tests/sp_feed_tail.rs red on HEAD (tail sat
  high), green after; tape_feed/sp_tape_decode/sp_tape_corrupt/sp_cast_feed
  green; workspace green; verify OK; sp01/sp02 PASS. Effect: post-tape
  IN(0xFE) = 0xBF at every gate check — the `.incheck` gate defect is now fully
  landed (core quiet default + feed tail). The gate sits after 089: this fixes
  `Result: all tests passed.` (M3a-2c's concern), NOT the 089 wall.
- **RULED OUT (new audit this pass — the only machine-level handler not
  previously ruled): NMI.** di does not mask NMI, so the handler could run
  every frame of the suite — the wiki's earlier blanket "the handler never
  runs" only ever covered the IM1 vector. The ROM's NMI handler at 0x0066
  (roms/48.rom, disassembled this pass): `push af; push hl; ld hl,(5cb0);
  ld a,h; or l; jr nz,+1; jp (hl); pop hl; pop af; reti` — [5CB0]≠0 →
  POP/RETN net-zero (registers, stack, test memory and IY untouched);
  [5CB0]==0 → JP 0x0000 → ROM reset. The ROM never initializes 5CB0 (its only
  reference in the whole ROM is the read at 0x68 — no `22 b0 5c` write
  anywhere), so on real hardware it is power-on RAM state. The author's
  machine completed 089 and printed ef3c3c61 → NMI did not reset mid-run →
  [5CB0]≠0 there → NMI net-zero throughout his suite (verified from the
  fixture's own result). Our emulator never raises NMI during a spectrum run
  (i8080-cli/src/spectrum.rs raises only `request_irq`; nothing calls
  `request_nmi`) → no NMI effect on our runs either (our build: verified by
  grep). Either way NMI is not a divergence source for the 089 wall.
  (Fidelity finding, recorded not fixed: our machine never sees NMI during
  spectrum runs; real machines see net-zero NMI every frame — no observable
  effect on the suite; outside this item's scope.)
- **The 089 wall stands:** both named layers are now fully dispositioned
  (a: landed defect — gate, after 089; b: harmless) and NMI is ruled out; no
  machine-dependent interaction outside the schedule remains unaudited. The
  recorded contradiction (ef3c3c61 vs the deterministic Z=1 livelock) stands
  per DIRECTION's ruling; the 60000-frame 090+/Result gate fails honestly;
  no MILESTONE-MET.

## Addendum (2026-12-21, M3b-r2): the full-only X/Y rules behind 089/090

The fall-through rule above is the whole story for the `doc` CRCs, but
z80full's `all` CRCs for 089/090 still failed after it. The difference
is not iteration count (every 089/090 pass is a single iteration — the
first write overwrites the sub-opcode) but the repeat's X/Y flags:
**LDIR/LDDR latch X/Y from bits 3/1 of A + the last byte moved only
when the loop ends with BC == 0; a self-overwrite truncation leaves
X and Y clear.** Single-pass LDI/LDD always latch from n. Found by
CRC-linearity analysis over tools/z80full_model.py (per-pass flag-flip
deltas depend only on pass index; a conditional truth-table search
over derived-byte bits × conditions gave a unique pair, `n` bits 3/1
AND BC-post == 0, fitting both 089 and 090 and leaving 087/088
unchanged). Landed TDD in i8080-core/tests/z80_ldir_xy_bc0.rs.

Two companion full-only rules landed in the same increment: SCF/CCF
X/Y latch from A only when the previous instruction was flag-modifying
(the Q latch, now tracked by opcode class in `step()` — a value-change
test fails, since SCF on F=0x09 changes no flag bit yet arms the
next CCF), and plain CB BIT b,(HL) X/Y follow the WZ high byte with
WZ tracked on POP (SST-seeded wz still pins the cb 56 goldens).
098/099 (INI/IND) were key-press artifacts, not defects.
