# TOOLS.md — toolchain, commands, gotchas

## Repo state
Brief-only stage: `GOAL.md`, `REFERENCES.md`, `LICENSES.md`, `.gitignore`.
**No source code yet** — no `Cargo.toml`, no crates. GOAL.md is the spec for
what gets built: an Intel 8080 emulator in Rust (CP/M runner, own assembler,
Space Invaders-compatible game machine with TUI + headless mode).

## Language and stack (from GOAL.md)
- Language: **Rust** (stable), no `unsafe`, no emulator/assembler crates.
  Terminal handling may use one small crate (e.g. `crossterm`) or std only.
- Build system: **Cargo workspace** with three crates:
  - `i8080-core` — CPU and machine, no I/O
  - `i8080-asm` — the assembler
  - `i8080-cli` — CP/M runner, TUI, headless
- Test runner: `cargo test`.
- Linter: `cargo clippy` (GOAL.md CI requires it). Formatter: `rustfmt` via
  `cargo fmt` (also required by CI).

## Installed toolchain (verified 2026-12-12)
| Tool | Version | Path |
|---|---|---|
| cargo | 1.100.1 | ~/.cargo/bin/cargo |
| rustc | 1.100.1 | ~/.cargo/bin/rustc |
| rustfmt | 1.11.0-stable | ~/.cargo/bin/rustfmt |
| clippy | 0.1.100 | ~/.cargo/bin/cargo-clippy |

rustup components installed: rustc, rust-std, rustfmt, clippy
(target x86_64-unknown-linux-gnu). No `rust-toolchain.toml` pin; stable is fine.

## Commands
```sh
cargo build --workspace                          # build
cargo test --workspace                           # tests
cargo fmt --all -- --check                       # format check (CI style)
cargo fmt --all                                  # format in place
cargo clippy --workspace --all-targets -- -D warnings   # lint (CI style)
```
Planned run commands (once `i8080-cli` exists):
```sh
cargo run --bin i8080 -- cpm TST8080.COM        # run a CP/M test program
cargo run --bin i8080 -- asm game.asm -o game.bin
cargo run --bin i8080                            # TUI (no args)
cargo run --bin i8080 -- play --headless --frames N --screenshot out.png games/<name>.bin
```

## Test fixtures (not in the repo)
The four CP/M test programs are downloaded, never committed (see LICENSES.md):
- https://altairclone.com/downloads/cpu_tests/TST8080.COM (+ TST8080.ASM, TST8080.PRN)
- https://altairclone.com/downloads/cpu_tests/8080PRE.COM
- https://altairclone.com/downloads/cpu_tests/CPUTEST.COM
- https://altairclone.com/downloads/cpu_tests/8080EXM.COM (+ 8080EXM.MAC)

Expected pass criteria (GOAL.md / superzazu README):
TST8080 → `CPU IS OPERATIONAL` (651 insns, 4924 cycles); 8080PRE →
`8080 Preliminary tests complete` (1061/7817); CPUTEST → `CPU TESTS OK`;
8080EXM → `PASS! crc is:<hex>` per line, ends `Tests complete`.
Assembler check: TST8080.ASM must assemble byte-identical to TST8080.COM
(0100h–06C5h, 1478 bytes; .COM is zero-padded to 1536).

## Gotchas
- **No `Cargo.toml` yet**: `verify.sh` prints a notice and exits 0 until the
  project is scaffolded; after that it is the real gate (fmt → clippy → test
  → build) and exits non-zero on any failure.
- 8080EXM executes ~2.9 billion instructions — it must finish in *minutes*.
  Keep such tests efficient (debug builds are slow; consider release mode or
  frame/instruction sampling for the long exerciser).
- Tests that use the fixtures above need network access to fetch them; CI does
  the download step (GOAL.md "Done means").
- CI requirement: build, tests, clippy, fmt on push/PR — `verify.sh` mirrors
  exactly that set (lint is cheap here).
- Never commit build output or binaries; `.gitignore` covers the usual
  artifacts. Game `.bin` files are built by the project's own assembler and
  are not committed either.
- The 8085-only instructions (RIM, SIM) are out of scope; CP/M support is only
  BDOS functions 0/2/9 via `CALL 0005h`.
