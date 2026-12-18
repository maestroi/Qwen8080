# Castaway Loader Death

M4c: the 9500-frame headless Castaway run must hold the game with no
`© 1982 Sinclair Research Ltd` line. The rung landed green; the item
check still fails — the game dies for a cause not in the recorded
handoffs.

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

## Cause (unverified — next rung's work)

The pre-fix deep trace (NOTES 2026-12-18, probe now reverted) found
the game entering the ROM key-wait via `CALL 0x0036` at f8936,
timing out, and the epilogue's extra POP AF eating the return
address so RET jumped to [0x5DC2] = 0x0000 → ROM boot re-runs →
copyright back. That chain was recorded on the PRE-fallthrough-fix
build; under the fixed build the death window moved to (9000, 9050]
and the chain has NOT been re-verified. Do not assume it carries over.
A re-run of the transition/stack trace at the new window is the next
step — the handoff's warning stands: deep traces killed prior
sessions' context; bracket the window first (this article's method),
trace narrowly.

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