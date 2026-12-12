# Changelog

All notable changes to this project are documented in this file. The format
follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

The release workflow (`.github/workflows/release.yml`) uses the `## [x.y.z]`
section matching the pushed `v*` tag as the GitHub Release notes; the tag must
match the version in `Cargo.toml`.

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
