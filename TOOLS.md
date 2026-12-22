# TOOLS.md

What the repo is built with, how to run it, and the gotchas.

## Language and stack

- **Language:** Rust (GOAL.md, Constraints).
- **Build system:** Cargo, as a **workspace** with three crates (planned layout, per GOAL.md):
  - `i8080-core` — CPU and Space Invaders machine, no I/O;
  - `i8080-asm` — the 8080 assembler (Intel mnemonics);
  - `i8080-cli` — the `i8080` binary: CP/M runner, TUI, headless mode.
- **Dependencies policy:** no unsafe, no emulator or assembler crates. Terminal handling may use one small crate (e.g. `crossterm`) or std only.
- **Test runner:** `cargo test` (unit + integration tests). There is no external test harness.
- **Linter / formatter:** `cargo clippy` and `cargo rustfmt` (both installed as rustup components).

## Toolchain versions needed

- Stable Rust via rustup. Installed here: **rustc/cargo 1.100.1** (2026-11), components `clippy`, `rustfmt` present.
- No `rust-toolchain.toml` is committed yet; anything depending on nightly is a violation of the constraints (keep it stable-only).
- No other toolchain is required to build. (Fetching the CP/M test programs needs plain `curl`/`wget`; see below.)

## Commands

```sh
cargo build --workspace            # build everything
cargo build --release              # needed for anything slow (see gotchas)
cargo test --workspace             # run all tests
cargo fmt --all -- --check         # format check
cargo clippy --workspace --all-targets -- -D warnings   # lint
cargo run -p i8080-cli -- cpm TST8080.COM              # run a CP/M test (once implemented)
cargo run -p i8080-cli -- asm game.asm -o game.bin    # assemble (once implemented)
```

The shipped binary name is `i8080` (GOAL.md usage: `i8080 cpm ...`, `i8080 asm ...`, bare `i8080` for the TUI). Install path per GOAL.md: `cargo install --path i8080-cli`.

Scratch tools (kept under `tools/`, one line each):

- `tools/crcmodel.py LOG` — folds z80doc SWEEP_LOG traces (V/D dumps; hook documented in its docstring) into the harness's raw reflected CRC-32 and prints the 011/012 doc-CRC comparison. Used to pin z80doc test 012's divergence (M3a-2c-r3).
- `tools/tty_ptycap.py SECONDS OUT prog...` — runs an i8080 terminal session on a pty for SECONDS (Ctrl-] at SECONDS), saves OUT.raw plus OUT: the replayed 64x24 cell grid (glyph + truecolor fg/bg RGB). The tty-vs-headless picture/pace evidence means.
- `tools/tty_ptykeys.py SECONDS MARKS OUT prog...` — like tty_ptycap, but sends keys at PTYKEYS="t:hexbytes,..." wall-clock seconds and replays the stream into OUT.mark<k> grids at MARKS (comma-separated seconds) — the tty key-response evidence means (compare marks: a key answer changes the glyphs).
- `tools/tty_cellcmp.py GRID SHOT.png...` — cell-diff of a tty_ptycap grid (glyph + colour) against headless screenshot PNGs: mismatched px per shot, 0 = the capture is that frame's picture, colours included.

## verify.sh

`./verify.sh` is the gate every increment must pass. It is adaptive:

- No `Cargo.toml` yet → nothing to check, exits 0 (bootstrap state).
- `Cargo.toml` present → runs, in order: `cargo fmt --check`, `cargo build --workspace --all-targets`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`. Any failure exits non-zero.

It deliberately does **not** contain the goal's acceptance checks (running TST8080/8080PRE/CPUTEST/8080EXM and matching their verdicts, assembler byte-compare against TST8080.PRN, headless game screenshots). Those fail until their milestone is done and belong to the plan items, not to the increment gate.

## Test programs (fixtures, not committed)

- Four CP/M test programs (TST8080.COM, 8080PRE.COM, CPUTEST.COM, 8080EXM.COM) plus TST8080.ASM/TST8080.PRN and 8080EXM.MAC are **not in the repo** (GOAL.md Constraints, LICENSES.md). Fetch from `https://altairclone.com/downloads/cpu_tests/` as needed; CI downloads them at test time.
- Put fetched fixtures somewhere ignored (e.g. `target/` or a gitignored directory), never `git add` them.

## SingleStepTests adapter (test-only, M10)

- `i8080-core/examples/sst_adapter.rs` — the per-instruction ground-truth adapter for `/home/openloop/.local/bin/openloop sst`. Not a user feature: an example binary, driven as a long-running stdin/stdout JSON process (one case line in → one state line out). It reports `pc sp a f b c d e h l ix iy af_ bc_ de_ hl_ iff1 iff2 i` + `ram` (the case's initial addresses ∪ every address the step wrote) and initializes the shadow set (`Cpu::set_shadow`), the interrupt flip-flops (`set_int_on`/`set_iff2`) and I/R (`set_i`/`set_r_reg`) from the case's keys; `set_wz`/`set_q` seed the generator-state keys the CB BIT (HL) and SCF X/Y rules read (wz not reported, q not compared — the generator's final q is just final f); the other sst keys (r im ei p) are omitted → not compared (ED 57/47/4F/5F pass on it — 5F's fix was in the core: R increments once per M1 fetch, the ED prefix's fetch included; the adapter serves the case's `"ports"` array from `in_port16` — the block I/O and IN r,(C) families pass on it); for ED B0/B1/B8/B9 it answers from the corpus's one-pass generator model (`ed_block_model`: one pass, frozen PC / match PC+2, pc-bits X/Y, B0/B1 +1, B8/B9 −1) while the core keeps the ZEXALL-pinned full run — suite b0/b1/b8/b9 → 4000/4000, 2026-12-20). Uses the core's test-only `RegState`/`Cpu::set_state`/`Cpu::get_state` surface (ARCHITECTURE.md).
- Run (build first: `cargo build --release -p i8080-core --example sst_adapter`):
  `/home/openloop/.local/bin/openloop sst --set z80 --all --op "ed 4a" -- ./target/release/examples/sst_adapter`
  (`--op` names an opcode file or prefix; `--all` reports each failing file's pass count instead of stopping at the first failing case; exit 0 = all pass.)
- `tools/z80sched089.py` — schedule-only model for z80doc test 089 (.ldir_nop): `python3 tools/z80sched089.py` recomputes passes 0-4 from the fixture's vec bytes with countmask = vec2 (`.copy` restores HL, so the third copy reads vec2 again, not vec3) and asserts the pass-4 fork (BC=0, F=0xff, DE=0x8330, HL=0x880c) plus the 65536-rotation geometry that turns .continue into `c0 03 c3 33 83`; exit 0 = fork reproduced, 1 = a premise fails (seen failing on a deliberately wrong vec byte). Evidence for wiki/Z80doc Stall.md, not a CPU test.
- `tools/sstcorpus.py` — corpus rule-mining over the sst corpus (`~/.cache/openloop/sst/z80/<op>.json`): `python3 tools/sstcorpus.py "ed 55" --rule retn` checks every case's golden `final` against a built-in final-state rule (retn = pc←[sp] little-endian, sp+=2, iff1←iff2; compared fields are the real machine's — generator-state keys i/r/ei/p/q/wz excluded; cases whose ram does not cover the rule's reads print as skipped, never as agreement) and prints the violation count + first violating case's fields; `--adapter BIN` additionally runs the sst_adapter per case printing golden-vs-actual first-diff fields. The suite verdict itself stays `openloop sst --op NAME --all`. Tests: `python3 tools/test_sstcorpus.py`.

## Gotchas

- **`target/` was missing from .gitignore** (fixed: added). Never commit build output or binaries.
- **8080EXM runs ~2.9 billion instructions.** Any test or check that executes it must run in `--release` (or a dedicated benchmark test with a relaxed/`#[ignore]` default) — a debug build would take hours, and the goal requires minutes.
- **`cargo clippy -D warnings` is part of the gate.** New clippy lints (rust updates add them) break `verify.sh`; when bumping toolchains, re-run clippy.
- The assembler-built game `.bin` files must also not be committed (GOAL.md Conventions); games are built from `games/<name>.asm` during build/test.
- `cargo fmt --check` fails on any unformatted code; run `cargo fmt --all` before committing.
- Test programs run *inside the emulator*, never on the host (GOAL.md Constraints) — don't shell out to anything to execute `.COM` files.
- No CI workflow files exist yet; GOAL.md "Done means" requires a CI job (build, tests, clippy, fmt + download/run of the four test programs) and a release workflow on `v*` tags. Until then `verify.sh` is the local equivalent of CI.

<!-- openloop:loop-tools -->
## OpenLoop's helpers (kept by the loop; do not edit this block)

- `/home/openloop/.local/bin/openloop play [--size 100x40] -- CMD ... < SCRIPT`: drives a terminal UI like a person (wait/expect text, type, key, screen FILE, ended); exits 0 when every step passes, else prints the failing step and the screen. Use it instead of hand-written tmux send-keys/sleep/capture-pane, also inside checks.
- `/home/openloop/.local/bin/openloop look SHOT [--before EARLIER] [--ref REFERENCE] -o OUT.png`: a screenshot side by side with an earlier one or a reference, changes in red, with a printed list of shapes and how far it agrees with the reference.
- `/home/openloop/.local/bin/openloop firstdiff A B [context-lines]`: the first line where two logs or traces differ, with context.
- `/home/openloop/.local/bin/openloop gate`: runs every acceptance check (CHECKS.md and each finished item's check) and lists each that fails; slow, so run it once in the background.
- `/home/openloop/.local/bin/openloop sst [--all] [--op NAME]... -- ADAPTER`: SingleStepTests per-instruction Z80 cases through this project's adapter; prints the first case that differs (run it bare once for the protocol).
<!-- /openloop:loop-tools -->
