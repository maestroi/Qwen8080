# FB Immediate EI

The sst corpus pins opcode FB (and its DD/FD-prefixed forms) as an interrupt
enable that sets IFF1 = IFF2 = 1 **in its own instruction** — not deferred to
the next one.

- **verified** (reference suite, `~/.cache/openloop/sst/z80/{fb,dd fb,fd fb}.json`,
  1000 cases each): every case ends iff1 = iff2 = 1 whatever the initial
  flip-flops were ((1,1)/(1,0)/(0,0)/(0,1) all occur, all → (1,1)); every other
  register, sp and memory untouched; pc+1 plain, pc+2 prefixed. Our build:
  `openloop sst --op "dd fb" --op "fb" --op "fd fb"` → 3000/3000 after the fix
  (NOTES.md 2026-12-19).
- The core's old model deferred the enable one instruction (an `ei_pending`
  field + a landing block in `step`, "Intel manual" EI). That only looked
  green while the sst adapter left iff1/iff2 unreported; the ED 55 item
  (66f0d78) made the adapter report them for every file, and the three FB
  files went red (first fail "DD FB 0001", iff2 want 1 got 0). Fix: FB sets
  `int_on`/`iff2` at once; the dead deferral machinery was removed; the test
  that pinned the deferred model (`m10_si_bus.rs`) was rewritten to the
  corpus rule (`tests/sst_fb_ei.rs` replays four corpus cases).
- Context from Sean Young, *The Undocumented Z80 Documented* 0.91, §5.3/§5.5
  (.git/openloop-ref copy): the real Z80's EI sets IFF1=IFF2=1 and "directly
  after an EI … interrupts aren't accepted … after the instruction after the
  EI" — the acceptance window, not the flip-flop timing, is what the corpus
  measures around; the corpus's flip-flop final state is the contract here.
  **theory**: the corpus rig's final state lands after the deferral window,
  so "immediate" is what the goldens encode; whether real-hardware FB differs
  from the deferred model in accept-window timing is unmeasured by this suite.
- Ruled out: an adapter artifact — the adapter seeds/reports iff1/iff2
  correctly (the ED 55 item proved the surface); the goldens are consistent
  across all 3000 cases.

Related: [[Sst Adapter]], [[Castaway Loader Death]] (the DD/FD fallthrough
family that made prefix-ignored sub-ops re-execute as plain Z80 opcodes).
