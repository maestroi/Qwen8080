# TOOLS.md — toolchain, commands and gotchas

Surveyed 2026-12-12. Repo state at that time: **documentation only**
(`GOAL.md`, `LICENSES.md`, `REFERENCES.md`, `.gitignore`). No `Cargo.toml`,
no `src/`, no code yet — the project is about to be scaffolded per `GOAL.md`.

## Language and stack (from GOAL.md)

- **Rust**, a cargo workspace with three crates:
  - `i8080-core` — Intel 8080 CPU + Space Invaders machine, no I/O;
  - `i8080-asm` — the 8080 assembler (Intel mnemonics: ORG, EQU, DB, DW, DS, labels, `;` comments, `0FFH` numbers);
  - `i8080-cli` — CP/M runner (`i8080 cpm FILE.COM`), TUI, headless mode (`i8080 play --headless ...`).
- Constraints: **no `unsafe`**, **no emulator or assembler crates**. Terminal
  handling may use one small crate (e.g. `crossterm`) or std only.
- The game lives in `games/<name>.asm` and is built by the project's own
  assembler; its machine code is never committed.

## Toolchain installed on this machine

| Tool | Version |
| --- | --- |
| rustc / cargo | 1.100.1 (stable, default toolchain) |
| rustup | 1.29.3 |
| cargo-clippy | 0.1.100 |
| rustfmt | 1.11.0-stable |
| shell `/bin/sh` | **dash** (POSIX only — no bash-isms in `verify.sh`) |

Installed rustup components: clippy, rustfmt, llvm-tools, rust-std.
Extra binaries available: `cargo-miri`, `cargo-llvm-cov`, `rust-analyzer`
(not needed for verify). `curl`, `wget`, `git` are on PATH.

## Commands

```sh
cargo fmt --all -- --check                                # formatting (CI requires fmt)
cargo clippy --workspace --all-targets -- -D warnings    # lint (CI requires clippy)
cargo build --workspace                                  # debug build
cargo build --release --workspace                       # release build (needed for slow tests)
cargo test --workspace                                  # unit + integration tests
```

Planned CLI usage once the code exists (GOAL.md):

```sh
i8080 cpm TST8080.COM          # run a CP/M test program, exit 0
i8080 asm game.asm -o game.bin # assemble 8080 source, exit 1 on error
i8080                          # full-screen TUI
i8080 play --headless --frames N --screenshot out.png games/<name>.bin
```

## Test fixtures (CP/M CPU test programs)

- **Not committed** (see `LICENSES.md`, GOAL.md constraints). `verify.sh`
  downloads them into `fixtures/` from `https://altairclone.com/downloads/cpu_tests/`
  with curl. Network reachability confirmed (HTTP 200 for TST8080.COM).
- Files fetched: `TST8080.COM`, `TST8080.ASM`, `8080PRE.COM`, `CPUTEST.COM`, `8080EXM.COM`.
- Expected verdicts (GOAL.md / superzazu README):
  - TST8080 → `CPU IS OPERATIONAL` (651 instructions, 4924 cycles);
  - 8080PRE → `8080 Preliminary tests complete` (1061 instructions, 7817 cycles);
  - CPUTEST → `CPU TESTS OK` (the `ABCDEF...` letters are passes, not errors);
  - 8080EXM → `PASS! crc is:<hex>` lines, ends with `Tests complete`
    (~2.9 billion instructions — **must** run against a `--release` build, minutes not hours).
- Assembler check: `i8080 asm TST8080.ASM -o out.bin` must reproduce
  `TST8080.COM` byte-for-byte after zero-padding the same way CP/M does
  (program is 0100h–06C5h = 1478 bytes; the .COM is 1536 bytes, padded to a
  whole 128-byte record).

## Gotchas

- **`/bin/sh` is dash.** Keep `verify.sh` strictly POSIX: no `[[ ]]`, arrays,
  `local`, or process substitution. Shebang is `#!/bin/sh` with `set -e`.
- **Empty-repo behavior:** `verify.sh` exits **1** with a clear message while
  the workspace is unscaffolded (no `Cargo.toml`). That is the intended gate:
  don't let a green "verify" pass on a repo with no code.
- **Debug builds are far too slow for 8080EXM** (~2.9e9 instructions). The
  CPU-test stage builds `--release` first.
- **Never commit binaries or build output** (GOAL.md). `target/` and
  `fixtures/` were added to `.gitignore` for this reason.
- GOAL.md's "Done means" also asks for CI (build/tests/clippy/fmt + downloaded
  fixtures) and a `v*`-tag release workflow; those are GitHub-side and out of
  scope for local `verify.sh`, which mirrors the same checks locally.
- Missing/invalid `.COM` must be a one-line error + exit 1, never a panic
  (GOAL.md) — keep that in mind when reading CLI exit codes in tests.