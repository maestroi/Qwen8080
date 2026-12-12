# i8080 — an Intel 8080 emulator in Rust

Runs CP/M test programs, assembles 8080 source, and hosts a Space Invaders
arcade game (milestone ladder: see `GOAL.md` / `PLAN.md`).

**Status: early (M2 done).** The binary builds and runs from this commit and
prints its usage; the `cpm`, `asm` and `play` subcommands land with their
milestones (M3+). Everything below is the install/run story that works from
this commit alone.

## Install

### Option A — download from GitHub Releases (linux x86_64)

Releases are cut automatically by pushing a `v*` tag (first one: `v0.1.0`).
Download the binary for the latest release, make it executable and run it:

```sh
curl -L -o i8080-linux-x86_64 \
  https://github.com/maestroi/Qwen8080/releases/latest/download/i8080-linux-x86_64
chmod +x i8080-linux-x86_64
./i8080-linux-x86_64
```

### Option B — build from source

Requires a stable Rust toolchain (rustup). From a fresh clone of the repo:

```sh
cargo build --release -p i8080-cli
./target/release/i8080
```

or install the binary into your cargo bin directory:

```sh
cargo install --path i8080-cli
i8080
```

The workspace has no external crate dependencies, so both builds work offline
(`Cargo.lock` pins the workspace).

## Run

```sh
./target/release/i8080     # prints the usage block, exits 1 until subcommands land (M3+)
./verify.sh                # the repo gate: fmt check, build, clippy, tests
```

## Repository layout

- `i8080-core/` — 8080 CPU and machine buses (no I/O)
- `i8080-asm/` — 8080 assembler (Intel mnemonics)
- `i8080-cli/` — the `i8080` binary
- `checks/` — one acceptance-check script per milestone (`./checks/m01.sh` … `./checks/m13.sh`)
- `.github/workflows/` — CI (push/PR) and release (`v*` tag) pipelines
