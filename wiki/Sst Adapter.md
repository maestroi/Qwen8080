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

## Still not settable/reportable — adapter gaps, not proven product bugs
- **theory** (DIRECTION ruling, unchanged): the port families (`ED IN` 40/48/…/78: the bus
  supplies no port data, `ports` not reported) and the interrupt-state families (RETN/RETI,
  `ED 57/5f`: `im/iff1/iff2/ei` neither settable via RegState nor reported) fail for the same
  class of reason; the adapter would need a port-feed and interrupt-state keys. The block
  family (ED a2/aa/b0-bb) sits behind the z80doc wall ruling — see [[Z80doc Stall]].