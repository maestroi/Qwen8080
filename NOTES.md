# NOTES

## M1 — Cargo workspace stands up (done this increment)

- Stood up the workspace per ARCHITECTURE.md: `Cargo.toml` (resolver 2) + `i8080-core` (Bus trait, Cpu state with read accessors, CpmBus, SiBus stub; `step` is `unimplemented!` until M2), `i8080-asm` (assemble() skeleton: empty source → Ok(vec![]), anything else → AsmError naming line+problem until M7), `i8080-cli` (bin `i8080` prints usage, exit 1 until subcommands land). TDD: tests written first (`i8080-core/tests/skeleton.rs`, `i8080-asm/tests/skeleton.rs`, `i8080-cli/tests/cli_skeleton.rs`), seen red, then implemented.
- ARCHITECTURE.md updated in this increment: status line (no longer docs-only) and the Cpu interface line gained the register read accessors the tests use — an addition, not a boundary change.
- The gate itself was proven failable: appending a badly formatted fn made `./verify.sh` exit 1 (`cargo fmt --check` diff); restored, gate green again.
- Evidence: `./verify.sh && echo $?` → ends `verify: OK` / `0` (excerpt in MILESTONE-MET; full run: fmt/build/clippy clean, 6 tests pass). Red phase: `cargo test --workspace` → exit 101, "error: could not find `Cargo.toml`".
- Next: M2 — embedded 8080 machine code at 0100h on CpmBus, BDOS fn 2/9 print captured from `CpmBus.out`; the `step` unimplemented!() is the red anchor for it.