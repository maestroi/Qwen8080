# Changelog

All notable changes to this project are documented in this file. The format
follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

The release workflow (`.github/workflows/release.yml`) uses the `## [x.y.z]`
section matching the pushed `v*` tag as the GitHub Release notes; the tag must
match the version in `Cargo.toml`.

## [0.3.0] - 2026-12-14

### Added

- The done state (GOAL "Done means"): CI on every push and pull request now
  also downloads ZEXDOC.COM and ZEXALL.COM from their source URLs and runs
  the GOAL outcomes 1–5 headless on `--cpu z80` — the Z80 quick runner
  (banner `Z80 instruction exerciser`, 67 `OK`, `Tests complete`), both
  exercisers from the `A>` prompt of a booted image, and the negative proof
  that the default 8080 does not complete ZEXDOC. Outcome 1 (the 8080
  unchanged: TST8080/8080EXM under `cpm` and from `A>`) stays proven by the
  existing jobs.
- README "Run on the Z80 (`--cpu z80`)" section: the quick runner, the boot
  and headless forms, and where to download ZEXDOC/ZEXALL (the URLs, not
  the files — GPL, never committed).

### Changed

- Version moves to 0.3.0; the release is tagged `v0.3.0` (the tag must match
  Cargo.toml, and the GitHub Release notes are this section).

## [0.2.0] - 2026-12-13

### Added

- CI proves the CP/M product end to end: on every push and pull request a
  fresh image is made with `mkdisk`, booted headless to `A>` and the GOAL
  outcomes are proven — sign-on, `DIR` and `NO FILE` (outcome 3), TST8080 run
  from the prompt (outcome 4), CP/M's own `ASM`/`LOAD` tools assembling and
  running a source (outcome 5), an `ED` write that survives reboot and comes
  back through `disk get` (outcome 6) — next to the four downloaded CPU test
  programs.
- README "Work with CP/M" section: make a disk (`mkdisk`), boot
  (`i8080 boot cpm.img`), the key map (Ctrl-C warm boot, Backspace, Ctrl-]
  quit) and moving files in and out (`disk put`/`disk get`/`disk ls`).

### Changed

- Version moves to 0.2.0; the release is tagged `v0.2.0` (the tag must match
  Cargo.toml, and the GitHub Release notes are this section).

## [0.1.0] - 2026-12-12

### Added

- Cargo workspace with three crates: `i8080-core` (8080 CPU and the CP/M /
  Space Invaders machine buses), `i8080-asm` (assembler skeleton), `i8080-cli`
  (the `i8080` binary).
- The emulator executes embedded 8080 machine code loaded at 0100h and prints
  through CP/M BDOS calls (MVI/LXI/CALL executed so far; the full instruction
  set lands with the later milestones).
- `./verify.sh` — the local gate: cargo fmt check, workspace build, clippy
  (`-D warnings`) and the test suite.
- `checks/m01.sh` … `checks/m13.sh` — one self-contained acceptance-check
  script per milestone in ACCEPTANCE.md.
- CI pipeline (`.github/workflows/ci.yml`): fmt, clippy, build and tests on
  every push and pull request, with the cargo build cached.
- Release pipeline (`.github/workflows/release.yml`): pushing a `v*` tag
  builds the linux x86_64 binary and publishes it to GitHub Releases with the
  matching CHANGELOG section as the release notes.
