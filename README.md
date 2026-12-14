# i8080 — an Intel 8080 emulator in Rust

Runs CP/M test programs, assembles 8080 source, and hosts a Space Invaders
arcade game (milestone ladder: see `GOAL.md` / `PLAN.md`).

**Status: `cpm`, `asm` and `play` all work.** All four CP/M CPU test programs run on this
build and pass (TST8080, 8080PRE, CPUTEST, 8080EXM — see [Run the CPU tests](#run-the-cpu-tests)),
the 8080 assembler assembles real source (see [Assemble 8080 source](#assemble-8080-source)),
and the Space Invaders arcade game plays in the terminal (see [Play the game](#play-the-game)).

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
./target/release/i8080 --help    # prints the usage block, exits 0
./verify.sh                      # the repo gate: fmt check, build, clippy, tests
```

## Work with CP/M

Make a bootable disk image — 256,256 bytes, the IBM 3740 8" format, with the
CP/M 2.2 system on its tracks and the Digital Research tools (PIP, ED, ASM,
LOAD, STAT, DDT, DUMP, SUBMIT, XSUB) as files. An existing file is never
overwritten without `--force`:

```sh
./target/release/i8080 mkdisk cpm.img
```

Boot it: a one-line sign-on (`64K CP/M 2.2` + the emulator's version), then
the `A>` prompt. A second image becomes drive B: (`i8080 boot cpm.img b.img`):

```sh
./target/release/i8080 boot cpm.img
```

At `A>` type CP/M commands exactly as on the real system: `DIR`,
`TYPE DUMP.ASM`, `STAT`, `B:`, `ED HELLO.ASM`, `ASM HELLO`, `LOAD HELLO`,
`HELLO`.

Key map:

| Key | Action |
| --- | --- |
| `Ctrl-C` | warm boot — reloads CP/M and returns to `A>`, as on the real system |
| `Backspace` | erases visibly (passed to CP/M as Ctrl-H) |
| `Ctrl-]` | quits the emulator from anywhere; the terminal is left exactly as it was (cursor visible, echo on, prompt on a clean line) |

Enter is CR; arrow keys are not part of CP/M and are ignored. Upper and lower
case are typed as is (the CCP upper-cases commands itself). Everything written
inside CP/M (ED, PIP, ASM's output) is in the image file right after the
program finishes, and is still there after the next `i8080 boot cpm.img` — a
killed emulator loses nothing already written.

Moving files in and out without booting:

```sh
./target/release/i8080 disk ls cpm.img              # list the image's files
./target/release/i8080 disk put cpm.img HELLO.ASM  # host -> image
./target/release/i8080 disk get cpm.img HELLO.ASM  # image -> host (-o out)
```

A missing or invalid file gives a one-line error and exit code 1, never a
panic.

## Run the CPU tests

The CPU tests are CP/M `.COM` programs run inside the emulator (never on the
host). Build the release binary, then run any of them:

```sh
cargo build --release -p i8080-cli
./target/release/i8080 cpm fixtures/TST8080.COM    # ends with: CPU IS OPERATIONAL
```

The four test programs come from <https://altairclone.com/downloads/cpu_tests/>
("8080 CPU test programs that run under CP/M"; provenance and licences in
`LICENSES.md`). They are **not committed** — `fixtures/` is gitignored — so a
fresh clone has none: download them yourself into `fixtures/`, or let the
repo's check scripts fetch them (`./checks/m06.sh` does exactly that):

- `TST8080.COM` — prints `CPU IS OPERATIONAL` and exits 0
- `8080PRE.COM` — prints `8080 Preliminary tests complete` and exits 0
- `CPUTEST.COM` — prints a run of passed-test letters then `CPU TESTS OK`
- `8080EXM.COM` — prints many `PASS! crc is:<hex>` lines and ends `Tests complete`
  (~2.9 billion instructions — use a release build, it finishes in seconds)

## Assemble 8080 source

The assembler takes Intel 8080 source (`.ASM`, tabs or spaces, `ORG` directive)
and writes a flat binary. Build the release binary first, then assemble:

```sh
cargo build --release -p i8080-cli
./target/release/i8080 asm fixtures/TST8080.ASM -o out.bin
```

A successful assemble is silent and writes the machine code to `out.bin`
(1478 bytes for `TST8080.ASM`, matching the first 1478 bytes of `TST8080.COM`;
CP/M zero-pads `.COM` files to whole 128-byte records).

A bad source line gives exactly one line on stderr, naming the file, the line
and the problem, and exits 1:

```sh
./target/release/i8080 asm bad.asm -o bad.bin
i8080: asm: bad.asm: line 2: invalid number '12G'
```

## Play the game

The arcade game (Space Invaders) needs a real terminal. From a build of this
repo:

```sh
cargo build --release -p i8080-cli
./target/release/i8080                 # game list: ↑/↓ choose, Enter play, Esc or q quit
./target/release/i8080 play games/invaders.bin
```

Key map (also shown on screen, in the list and during play):

| Key | Action |
| --- | --- |
| `C` | coin (adds a credit) |
| `1` | start one-player game |
| `←` / `→` or `A` / `D` | move the ship |
| `Space` | fire |
| `P` | pause |
| `Esc` | back to the list / quit |

For checks without a terminal, headless runs write a PNG per phase:

```sh
./target/release/i8080 play --headless --frames 60 --screenshot out.png games/invaders.bin
./target/release/i8080 play --headless --frames 60 --screenshot out.png --keys keys.txt games/invaders.bin
# keys.txt: one "<frame> <key> <press|release>" line per event, e.g. "30 coin press"
```

## Repository layout

- `i8080-core/` — 8080 CPU and machine buses (no I/O)
- `i8080-asm/` — 8080 assembler (Intel mnemonics)
- `i8080-cli/` — the `i8080` binary
- `checks/` — one acceptance-check script per milestone (`./checks/m01.sh` … `./checks/m13.sh`)
- `fixtures/` — the CP/M test programs (gitignored; fetched from [altairclone.com](https://altairclone.com/downloads/cpu_tests/), see "Run the CPU tests")
- `.github/workflows/` — CI (push/PR) and release (`v*` tag) pipelines
