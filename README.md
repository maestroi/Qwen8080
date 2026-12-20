# i8080 — an Intel 8080 emulator in Rust

Runs CP/M test programs, assembles 8080 source, and hosts a Space Invaders
arcade game (milestone ladder: see `GOAL.md` / `PLAN.md`).

**Status: `cpm`, `asm`, `play`, `basic`, the 4 MB hard disk, HI-TECH C and
the ZX Spectrum 48K (`spectrum`) all work.** All four CP/M CPU test programs run on this
build and pass (TST8080, 8080PRE, CPUTEST, 8080EXM — see [Run the CPU tests](#run-the-cpu-tests)),
the 8080 assembler assembles real source (see [Assemble 8080 source](#assemble-8080-source)),
the Space Invaders arcade game plays in the terminal (see [Play the game](#play-the-game)),
and a Zilog Z80 passes ZEXDOC and ZEXALL with `--cpu z80` (see [Run on the Z80](#run-on-the-z80--cpu-z80)).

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

The workspace's only external crate is `crossterm` (terminal handling);
`Cargo.lock` pins it, so the first build needs network access to fetch it and
later builds are reproducible.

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
the `A>` prompt. A second image becomes drive B: (`i8080 boot cpm.img b.img`).
Bare `./target/release/i8080` on a terminal does the same against `cpm.img`
in the current directory, created on first run (never overwritten):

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

## Run on the Z80 (`--cpu z80`)

`--cpu z80` picks the Zilog Z80 for every command that runs code; without it
everything runs on the 8080, as today. The standard Z80 instruction
exercisers (Frank D. Cringle, GPL v2 or later) are **not committed** —
download them yourself into `fixtures/` (the repo's check scripts fetch them
from the same URLs):

- `ZEXDOC.COM` — masks flag bits 3 and 5 out of every compare:
  <https://raw.githubusercontent.com/anotherlin/z80emu/master/testfiles/zexdoc.com>
- `ZEXALL.COM` — checks all eight flag bits:
  <https://raw.githubusercontent.com/anotherlin/z80emu/master/testfiles/zexall.com>

Quick runner — each prints the banner `Z80 instruction exerciser`, 67
dot-padded `  OK` lines and `Tests complete` (release build; each run takes
under a minute):

```sh
./target/release/i8080 cpm --cpu z80 fixtures/ZEXDOC.COM
./target/release/i8080 cpm --cpu z80 fixtures/ZEXALL.COM
```

From the `A>` prompt of a booted CP/M machine (CP/M itself is 8080 code and
runs unchanged on the Z80):

```sh
./target/release/i8080 mkdisk cpm.img
./target/release/i8080 disk put cpm.img fixtures/ZEXDOC.COM fixtures/ZEXALL.COM
./target/release/i8080 boot --cpu z80 cpm.img    # then type ZEXDOC or ZEXALL at A>
```

Headless (no terminal — prints the console output, ending back at `A>`):

```sh
printf '100 ZEXDOC\n100 \n' > keys.txt
./target/release/i8080 boot --cpu z80 --headless --keys keys.txt --until 'A>' cpm.img
```

The 8080 stays an 8080: `i8080 cpm fixtures/ZEXDOC.COM` with no `--cpu z80`
does not end with all 67 `OK` and `Tests complete` (ZEXDOC is Z80-only).

## BBC BASIC (`i8080 basic`)

`i8080 basic` switches straight into BBC BASIC (Z80) the way the Z80 home
computers of the early 1980s started in BASIC — no CP/M prompt first, and
nothing to download (the unmodified program ships inside the emulator):

```sh
./target/release/i8080 basic
```

The screen shows the sign-on `BBC BASIC (Z80) Version 5.00` and
`(C) Copyright R.T.Russell 2025`, then the `>` prompt. Type numbered lines,
`RUN` and `LIST` them, and leave with `*BYE` (the OSCLI exit — a bare `BYE`
is not a keyword in the unmodified ROM and answers "Mistake"): the emulator
leaves back at your shell on a clean line, the terminal as it was. `Ctrl-]`
quits from anywhere:

```basic
10 FOR I=1 TO 3
20 PRINT I*I
30 NEXT
```

`RUN` prints three lines ending in `1`, `4` and `9`; `LIST` shows the three
lines. With a disk image (`i8080 mkdisk work.img`, then
`./target/release/i8080 basic work.img`), `SAVE "SQUARES"` writes the
program to the image (`disk ls` lists `SQUARES.BBC` — BASIC adds the `.BBC`
extension when none is given) and `LOAD "SQUARES"` reads it back, also after
the next start. Without an image BASIC runs on a blank in-memory disk and a
one line before the sign-on says saved programs are lost on exit.

Headless, for checks without a terminal (same keys-file format as `boot`:
one `<delay-ms> <text>` line per event, an empty text line is Enter) — it
prints the console output and exits 0:

```sh
printf '100 10 PRINT 6*7\n100 \n100 RUN\n100 \n100 *BYE\n100 \n' > keys.txt
./target/release/i8080 basic --headless --keys keys.txt             # ends with 42
./target/release/i8080 basic --headless --keys keys.txt work.img    # with a disk
```

Licence and credit: BBC BASIC is (C) Copyright R.T.Russell 2025, written by
R.T. Russell (the BBCZ80 repo, `bin/cpm/BBCBASIC.COM`), and is distributed
under its zlib-style licence (`licence.txt`, recorded in `LICENSES.md`),
which allows shipping the unmodified program with this one. The name "BBC
BASIC" is used by permission of the BBC and does not pass to a derived or
forked work, so the emulator ships the original file, unchanged.

## The 4 MB hard disk

`i8080 mkdisk --hd` writes a new 4 MB hard-disk image — z80pack's format
(128-byte sectors × 128 sectors × 255 tracks = 4,177,920 bytes, 2K blocks,
no system tracks) — holding the Digital Research tools as files, as `mkdisk`
does for the 8" disk. `disk ls/put/get` work on both kinds; the kind is
known from the file size, and an image of any other size gives a one-line
error:

```sh
./target/release/i8080 mkdisk --hd work.img
./target/release/i8080 disk put work.img HELLO.ASM
./target/release/i8080 disk ls work.img
```

Boot it on the Z80 — the same one-line sign-on and `A>` as the 8" boot (the
disk has no system tracks, so the emulator loads CP/M itself):

```sh
./target/release/i8080 boot --cpu z80 work.img   # DIR lists the tools, STAT about 4 MB
```

A second image, if given, is drive B: (either kind). Standard tools read the
images: `cpmls -f z80pack-hd work.img` (cpmtools) lists the same files as
`i8080 disk ls work.img`.

## HI-TECH C

Write and run C on the emulated machine. HI-TECH C v3.09 for CP/M is
provided free of charge for any use, private or commercial, strictly as-is,
on condition that the copyright remains with HI-TECH Software — download the
compiler from <https://github.com/agn453/HI-TECH-Z80-C> (the URLs are here,
the files are never committed). Its `dist/` folder holds the driver
`C309-22.COM` (install it as `C.COM`), the passes `CPP.COM`, `P1.COM`,
`CGEN.COM`, `OPTIM.COM`, `ZAS.COM`, `LINQ.COM`, the loader `$EXEC.COM` (the
driver cannot load or run a program without it), the start-up module
`CRTCPM.OBJ`, the library `LIBC.LIB` and the `*.H` headers — about 300 KB,
more than the 8" disk's 241 KB, which is why the compiler lives on the 4 MB
hard disk.

A first program — `HELLO.C`:

```c
main() { printf("hello, world\n"); }
```

Put everything on a fresh hard disk and compile (the driver runs its passes
from drive A:, user 0):

```sh
./target/release/i8080 mkdisk --hd hd.img
./target/release/i8080 disk put hd.img C.COM CPP.COM P1.COM CGEN.COM \
  OPTIM.COM ZAS.COM LINQ.COM '$EXEC.COM' CRTCPM.OBJ LIBC.LIB *.H HELLO.C
./target/release/i8080 boot --cpu z80 hd.img
```

At `A>` type `C HELLO.C`: the sign-on `Hi-Tech Z80 C Compiler (CP/M-80)
V3.09-22` and `Copyright (C) 1984-87 HI-TECH SOFTWARE` scroll by, then `A>`
again — and `HELLO` runs the program it built, printing `hello, world`. The
same `HELLO.COM` run by the 8080 (`i8080 cpm HELLO.COM`, no `--cpu z80`)
prints `This CP/M program requires a Z80 CPU.` instead — programs it builds
check the CPU at start.

## ZX Spectrum 48K (`i8080 spectrum`)

`i8080 spectrum` switches on a ZX Spectrum 48K with the embedded 16K ROM
(no download): a white screen with `© 1982 Sinclair Research Ltd` at the
bottom. Type Sinclair BASIC as on the real machine — in K mode a letter key
gives its keyword (`P` → `PRINT`), CAPS SHIFT is Shift, SYMBOL SHIFT+P is
`"`; ENTER stores or runs a line, `RUN` and `LIST` (the `K` key in K mode)
work as on the machine. Without `--graphics` the picture is coloured text
blocks; `--graphics` draws real pixels (kitty protocol on kitty, sixel
elsewhere). `Ctrl-]` quits from anywhere and leaves the terminal as it was:

```sh
./target/release/i8080 spectrum                  # terminal session
./target/release/i8080 spectrum --graphics       # real pixels
./target/release/i8080 spectrum game.tap         # loads the tape at once
./target/release/i8080 spectrum game.z80         # or a .sna snapshot
```

A `.tap` loads at once as if `LOAD ""` had been typed; a later `LOAD ""`
reads its next block, and a block whose checksum is wrong gives the ROM's
own `R Tape loading error`. F2 saves a `.z80` snapshot next to the loaded
file (or as `snapshot.z80` in the current directory) and prints its name;
loading that file resumes from the same moment. Tapes and snapshots are
fetched test inputs, never committed — `fixtures/` is gitignored (the
z80test tapes: <https://github.com/raxoft/z80test/releases/download/v1.2a/z80test-1.2a.zip>;
Castaway: <https://www.usebox.net/jjm/castaway/castaway.zip>). A missing or
invalid file gives a one-line error and exit code 1, never a panic.

For checks without a terminal, headless runs write the 352×288 picture
(256×192 screen + border):

```sh
./target/release/i8080 spectrum --headless --frames 100 --screenshot boot.png
# bottom line, read with the ROM's own charset: © 1982 Sinclair Research Ltd
./target/release/i8080 spectrum fixtures/z80test/z80test-1.2a/z80doc.tap \
  --headless --frames 24000 --screenshot z80doc.png
# ends with: Result: all tests passed.
```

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
./target/release/i8080 games           # game list: ↑/↓ choose, Enter play, Esc or q quit
./target/release/i8080 play games/invaders.bin
./target/release/i8080 play --graphics games/invaders.bin
                                       # real pixels at the machine's aspect: kitty's
                                       # protocol on kitty, sixel on xterm -six/foot/tmux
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
