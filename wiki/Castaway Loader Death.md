# Castaway Loader Death

M4c: the 9500-frame headless Castaway run must hold the game with no
`© 1982 Sinclair Research Ltd` line. **M4c-3 pinned and fixed the cause**
(the Z80 IM 2 word-fetch, next section): the 9500-frame run now holds the
game with no `©` line (re-checked at 11000/13000 frames), sp01/sp02 PASS,
`./verify.sh` OK.

## Cause (RESOLVED — M4c-3: the IM 2 word-fetch)

The root divergence was in `i8080-core` `Cpu::service_irq`: the IM 2 arm
set `pc = (I << 8) | vector` — the vector-table **address** — instead of
reading the 16-bit word stored there and calling to it. UM0080 (the Z80
documented manual, `.git/openloop-ref/z80-documented.pdf`, "Interrupt Mode
2") is explicit: "A call is made to the address read from memory. What
address is read from is calculated as follows: (I register) × 256 + (value
on bus). ... Of course a word (two bytes) are read, making the address
where the call is made to."

The game's own interrupt design (its `int.h` `setup_int`: `memset`
`D000h-D101h` with `0D1h`, then `JP _isr` at `D1D1h`) only works with the
word-fetch: the floating-bus vector `0FFh` makes the ack read the word at
`D0FFh` = `D1D1h` and call it, landing on the `JP _isr`. Without the
word-fetch the ack landed on `D0FFh` itself and ran the `0D1h` filler as
code — the three `POP DE`s (the "sled") that consumed the interrupted PC
the ack had just pushed, so `_isr`'s `RET` popped a stale stack slot
(`[5DC2]` = `CCB8h`, an empty record region) instead of the game. That is
the whole "mechanism" below: `RET`→`CCB8` (zeros) → NOP-walk → `CCD0`
record's `CALL 0036` → the ROM key-scan loop the machine never left, and
the `©` screen back at f9015. The "handler chain works exactly as the game
wrote it" reading was the derailment path, not the design.

Fix: `service_irq`'s IM 2 arm reads the word at `(I << 8) | vector`
(little-endian) and calls to it. TDD: new `i8080-core/tests/z80_im2_table.rs`
(red on HEAD — ack set `pc` to `0D0FFh`/`4000h`, the table address — green
with the fix), plus the re-pinned `z80_int.rs` IM 2 case and the reworked
`sp_irq_pulse.rs` (which now stores distinct handler words in the `0FFh`
and `038h` slots to observe the floating-bus vector through the word-fetch).
Ground truth: UM0080's interrupt chapter, not this program's output.

## What landed (verified)

- `d341580`: DD/FD 0x76 = two-byte no-op per sst (was 8080 HALT
  fallthrough); ULA floating-bus IRQ vector `0xFF` in
  `i8080-cli/src/spectrum.rs` `run_budget` (was `0x38`). TDD:
  `i8080-core/tests/z80_index_undef.rs` (dd/fd 76 red on HEAD) and
  `i8080-cli/tests/sp_irq_pulse.rs` (red on HEAD, pc 0x4038 → 0x40FF
  with the fix). sst dd/fd 0x62-0x7F: 60000/60000.
- `ea2d67b`: the wider fallthrough category — DD/FD + a documented
  non-index sub-op now re-executes SUB as a plain Z80 opcode in ONE
  instruction (the `_` arm re-enters `execute` with the sub-op). The
  8080 fallthrough had split one hardware instruction in two (prefix
  byte as a one-byte no-op, SUB left for the next step) and desynced
  the stream. sst goldens pin DD C9 = RET, DD D9 = EXX, DD 01 = LD
  BC,nn, DD 80 = ADD A,B (Z80 flags), DD FB = EI (defer guard fixed
  to survive prefixed EI), DD C7 = RST 0, DD 3D = DEC A. sst dd/fd
  full sweep: 1008254/1016000 — the remaining 10 files are the
  documented adapter artifacts (08/d9 alternate sets, db ports) + the
  pre-existing SCF/CCF X/Y ruling (37/3f fail identically unprefixed).
- verify OK, sp01/sp02 PASS at `ea2d67b`.

## The death window (verified, screenshot bracketing, no code change)

Under the fixed build: copyright absent at f9000 (screen = two-color
white/black graphics, no text — candidate for the game's own screen,
M4b saw it first at ~8955; NOT verified), copyright present at f9050,
f9100, f9200, f9250, f9500. Death ∈ (9000, 9050]. Pre-fix the
reappearance sat between 8990 and 9020 — the fixes did not make it
worse, and did not save the game either.

## Cause (settled this pass: BOTH named candidates refuted; mechanism found, root divergence NOT pinned)

M4c-2 scoped the window (9014, 9015] (death frame bracketed by
screenshot: f9014 no `©`, f9015 `©` back) and re-traced it on the
fixed build (lead=0 baseline; the IRQ-lead experiment was reverted).
Findings, each with the command in NOTES.md:

- **Candidate (a) IRQ ask position — REFUTED as a fix.** Sweeping the
  IRQ from the frame boundary backwards (`I8080_IRQ_LEAD` T-states,
  temporary note_cycles change, since reverted): the `! ©` check goes
  vacuously green at lead ≥ ~1920, but the surviving screens are
  `R Tape loading error, 0:1` / BASIC-editor garbage, NOT the game —
  moving the IRQ breaks the loader's own timing. No IRQ position both
  loads and survives, so (a) cannot be landed without a vacuous pass
  (DIRECTION/wiki: a dead screen passes the check; do not weaken it).
- **Candidate (b) `[5dc2]` slot value — REFUTED.** At the CALL 0x0036
  (t=624520241, f8936.02, sp=5DC2) the slot holds `B8 CC` (the correct
  return 0xCCB8), re-confirming the handoff. The slot is not diverged.
- **Mechanism (verified, our build):** the machine enters the ROM at
  f8936.02 via `CALL 0x0036` and never returns to game code (no
  ROM→game transition through f9016). The handoff's chain shows why:
  the game's `6ae3` RETs to `ccb8`, but `ccb8` is NOPs. A sampled
  region timeline (tests/sp_cast_zero.rs, since removed) pins it:
  CCB0 is zero at EVERY sample f500…f8934 — it was NEVER code — while
  B9F0 turns into code between f6000 and f8000 (`D5 11 B3 BA EB FD 6B
  FD …`) and D0F0 between f8900 and f8934 (`D1 D1 …`). So the game
  writes those regions late in its run, and its RET target `ccb8`
  points at a region that never held code. The machine NOP-walks the
  zeros into the ROM's 15DE dispatch loop, whose fill (0x11DD `ld
  (hl),02`) then zeroes B9F0/D0F0 outright by f8994-f9000; `[5DC2]`
  ends 0x0000 and the terminal RET-to-0 matches the pre-fix chain's
  end state (not its pre-fix cause).

So the death is real and our bug, but the named causes are wrong: the
divergence is the game's control flow RETing into the never-written
`ccb8` (and the late B9F0/D0F0 writes). **Why ccb8 is zero / why the
game RETs there is NOT established** — next rung: trace what writes
B9F0/D0F0 (the game's late code generation) and whether a write to the
ccb8 region was dropped or the stack/control flow diverged, scoped
before f8936 (deep traces killed prior sessions). The pre-fix "extra
POP AF" chain does NOT carry over (the slot is correct at the CALL;
ccb8 was never code, not zeroed-after).

## Ruled out

- `fd 62` as the death cause: the handoff's claim ("fd 62 at 0xb9f7
  jumped to 0xd0ff", "ix 10865→16278, iy unchanged") is backwards AND
  stale. The sst corpus's "FD 62 0000" shows ix UNCHANGED, iy
  0xD696→0x3F96 (LD IYH,D), and fd 62 was already green on HEAD
  (M5a-4 register-direct cells). LESSONS.md line 43 repeats the
  inverted claim (corrected here, not in LESSONS per the prior
  session's ruling).
- The 0x38→0xFF IRQ vector alone: landed, sst-pinned, but the game
  still died (window ~8990-9020 pre-fallthrough-fix).
- The fallthrough category alone: landed (141 sub-ops/prefix), sst
  1008254/1016000, but the game still died (window (9000, 9050]).
- DD 27 as an index DEC: it is DAA under the prefix and passes
  (earlier "ix/flags self-contradict" read was a misread).