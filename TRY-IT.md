# TRY-IT — check this goal yourself

A guide for a person with no context: build `i8080`, then work through every
outcome of GOAL.md's "Success looks like" — the Z80-software goal, v0.4.0
(BBC BASIC, the 4 MB hard disk, HI-TECH C); step 7 adds the ZX Spectrum. Every command below was run
against a fresh clone of this repo on 2026-12-16 (`git clone . $(mktemp -d)`,
release build); the quoted output is the real output, and each step names the
evidence file under `.git/openloop-evidence/` it should match. Quoted sign-on
lines say `i8080 0.4.0` — the version string comes from Cargo.toml; the rest
is exact.

## What to install or build

- A stable Rust toolchain (rustup). From a fresh clone of the repo:

  ```sh
  cargo build --release -p i8080-cli
  ```

  Real: `Compiling i8080-core v0.4.0 … Finished 'release' profile [optimized]
  target(s) in 3.85s` — it builds `./target/release/i8080` and assembles the
  game (`games/invaders.bin`, via build.rs). The only external crate is
  `crossterm`; `Cargo.lock` pins it. (Or install a published binary — README
  "Option A"; each GitHub Release carries the `i8080-linux-x86_64` asset.)
- `./target/release/i8080 --help` prints the usage block and exits 0.
- The test programs are NOT in the repo (GOAL Constraints; `fixtures/` is
  gitignored) — fetch them into the clone yourself:

  ```sh
  mkdir -p fixtures
  base=https://altairclone.com/downloads/cpu_tests
  curl -fsSL -o fixtures/TST8080.COM "$base/TST8080.COM"
  curl -fsSL -o fixtures/TST8080.ASM "$base/TST8080.ASM"
  curl -fsSL -o fixtures/8080EXM.COM "$base/8080EXM.COM"
  curl -fsSL -o fixtures/ZEXDOC.COM https://raw.githubusercontent.com/anotherlin/z80emu/master/testfiles/zexdoc.com
  curl -fsSL -o fixtures/ZEXALL.COM https://raw.githubusercontent.com/anotherlin/z80emu/master/testfiles/zexall.com
  ```

  (The HI-TECH C compiler files come from their own URL, fetched in step 6.)
- Shortcut: `./checks/sw02.sh` … `./checks/sw07.sh` run this goal's commands
  and print `swNN: PASS` (evidence: `.git/openloop-evidence/swNN.txt`);
  `./checks/sw01.sh` is verify + cpm01–09 verbatim.

## Step 1 — outcome 1: nothing that works today breaks

1. `./verify.sh` — the repo gate (fmt, build, clippy, all tests). See the
   last line: `verify: OK` (my fresh-clone run: rc 0).
2. The 8080 verdicts under the default CPU:

   ```sh
   ./target/release/i8080 cpm fixtures/TST8080.COM   # ends:  CPU IS OPERATIONAL
   ./target/release/i8080 cpm fixtures/8080EXM.COM   # ends:  Tests complete
   ```

   TST8080 prints `MICROCOSM ASSOCIATES 8080/8085 CPU DIAGNOSTIC` …
   `VERSION 1.0  (C) 1980` … ` CPU IS OPERATIONAL`; 8080EXM prints 25
   `  PASS! crc is:` lines and ends `Tests complete` (release build — seconds,
   it is ~2.9 billion instructions).
3. The assembler still reproduces the reference byte for byte:
   `./target/release/i8080 asm fixtures/TST8080.ASM -o out.bin` — silent,
   exit 0 — then `cmp -n $(stat -c %s out.bin) out.bin fixtures/TST8080.COM`
   — silent (1478 bytes, identical over the output length).
4. The Z80 exercisers on the quick runner (each under a minute):

   ```sh
   ./target/release/i8080 cpm --cpu z80 fixtures/ZEXDOC.COM
   ./target/release/i8080 cpm --cpu z80 fixtures/ZEXALL.COM
   ```

   Each prints the banner `Z80 instruction exerciser`, then 67 dot-padded
   `  OK` lines, then `Tests complete` (my run: 67 each, rc 0).
5. The game still opens: `./target/release/i8080 games` in a terminal shows
   the game list (the same screen the bare command used to open, before the
   bare path became CP/M-at-once) — matches
   `.git/openloop-evidence/ux/M15-1214-2209-Release-play-a-fresh-tester/01-noargs-list.txt`
   (`SPACE INVADERS — game list`, `↑/↓ choose   Enter play   Esc or q quit`,
   `invaders.bin   SPACE INVADERS`). Enter plays it; Esc or q quits.

## Step 2 — outcome 2: BBC BASIC at once

6. `./target/release/i8080 basic` — first line the lost-saves warning
   `i8080: basic: no disk image — programs you SAVE are lost on exit`, then
   the sign-on `BBC BASIC (Z80) Version 5.00` and
   `(C) Copyright R.T.Russell 2025`, then the `>` prompt. Type the numbered
   lines and run them:

   ```
   10 FOR I=1 TO 3
   20 PRINT I*I
   30 NEXT
   RUN
   ```

   Three lines ending in `1`, `4` and `9` (right-aligned: `         1` …);
   `LIST` shows the three lines; `*BYE` (the OSCLI exit — a bare `BYE`
   answers "Mistake") leaves the emulator back at your shell on a clean
   line; `Ctrl-]` quits from
   anywhere. Real-terminal evidence:
   `.git/openloop-evidence/ux/M7-1216-0038-The-C-machine-like-a/05-basic-signon.txt`,
   `06-basic-run.txt`, `07-basic-list.txt`.
7. Headless form (no terminal), real output, exit 0:

   ```sh
   printf '100 10 FOR I=1 TO 3\n100 \n100 20 PRINT I*I\n100 \n100 30 NEXT\n100 \n100 RUN\n100 \n100 LIST\n100 \n100 *BYE\n100 \n' > k.txt
   ./target/release/i8080 basic --headless --keys k.txt
   ```

   prints the warning, the sign-on, the `>`-echoed lines, the three result
   lines `         1` / `         4` / `         9`, the LIST
   (`   10 FOR I=1 TO 3` …) and `>*BYE` as its last line — the run ends
   there, back at the shell (T4: the warm boot ends the session, no `A>`).
   Evidence: `sw02.txt`.

## Step 3 — outcome 3: a saved program survives

8. `./target/release/i8080 mkdisk work.img` (rc 0), then
   `./target/release/i8080 basic work.img`: type the program, `SAVE "SQUARES"`,
   `*BYE`. Start `./target/release/i8080 basic work.img` again,
   `LOAD "SQUARES"`, `RUN` — the same three lines. Headless, real output:

   ```sh
   printf '100 10 FOR I=1 TO 3\n100 \n100 20 PRINT I*I\n100 \n100 30 NEXT\n100 \n100 SAVE "SQUARES"\n100 \n100 *BYE\n100 \n' > ks.txt
   ./target/release/i8080 basic --headless --keys ks.txt work.img
   ./target/release/i8080 disk ls work.img
   printf '100 LOAD "SQUARES"\n100 \n100 RUN\n100 \n100 *BYE\n100 \n' > kl.txt
   ./target/release/i8080 basic --headless --keys kl.txt work.img
   ```

   `disk ls` lists `SQUARES.BBC` beside the nine DRI tools (BASIC adds the
   `.BBC` extension when none is given); the reload `RUN` prints `1`/`4`/`9`
   again, rc 0 each. Evidence: `sw03.txt`.

## Step 4 — outcome 4: the 4 MB hard disk

9. `./target/release/i8080 mkdisk --hd hd.img` — rc 0, and
   `stat -c %s hd.img` prints `4177920` (z80pack-hd: 128-byte sectors × 128 ×
   255 tracks).
10. `./target/release/i8080 boot --cpu z80 hd.img` — the one-line sign-on
    `64K CP/M 2.2 i8080 0.4.0` (the emulator loads CP/M itself; the disk has
    no system tracks), then `A>`; `DIR` lists the Digital Research tools
    (`A: PIP      COM : ED       COM : ASM      COM : LOAD     COM` …);
    `STAT` prints `A: R/W, Space: 4004k`. Headless, real output, exit 0:

    ```sh
    printf '100 DIR\n100 \n100 STAT\n100 \n100 ^]\n' > kh.txt
    ./target/release/i8080 boot --cpu z80 --headless --keys kh.txt hd.img
    ```

    Evidence: `sw04.txt`; the real-terminal DIR screen is
    `.git/openloop-evidence/ux/M7-1216-0046-re-check-grep-q-EXEC/02-after-DIR.txt`.
11. cpmtools reads it too: `cpmls -f z80pack-hd hd.img` lists the same files
    as `./target/release/i8080 disk ls hd.img` — including `SQUARES.BBC`
    (my run: normalized diff clean over all listed files).

## Step 5 — outcome 5: HI-TECH C builds and runs a program

12. Fetch the compiler from its source URL (README "HI-TECH C" — the files
    are never committed) and put everything, `$EXEC.COM` included (without
    it `C HELLO.C` ends at `Can't execute $EXEC` + `HELLO?`):

    ```sh
    curl -fsSL -o /tmp/hitech.tar.gz https://github.com/agn453/HI-TECH-Z80-C/archive/refs/heads/master.tar.gz
    tar -xzf /tmp/hitech.tar.gz && cp HI-TECH-Z80-C-master/dist/* . && mv C309-22.COM C.COM
    printf 'main() { printf("hello, world\\n"); }\n' > HELLO.C
    ./target/release/i8080 disk put hd.img C.COM CPP.COM P1.COM CGEN.COM OPTIM.COM ZAS.COM LINQ.COM '$EXEC.COM' CRTCPM.OBJ LIBC.LIB *.H HELLO.C
    ```

    All silent, exit 0 (my run: the full dist + HELLO.C in one put).
13. `./target/release/i8080 boot --cpu z80 hd.img`, at `A>` type
    `C HELLO.C`: the sign-on `Hi-Tech Z80 C Compiler (CP/M-80) V3.09-22` and
    `Copyright (C) 1984-87 HI-TECH SOFTWARE` scroll by, then `A>` again;
    wait for the compile to finish, then type `HELLO` → `hello, world`.
    (Keys typed while the compiler runs lose their first character — a known
    console gap, filed later; my real-terminal run paused after the banner:
    evidence `.../03-compiling.txt`, `04-after-C.txt`, `06-hello.txt`.)
    Headless, real output, exit 0:

    ```sh
    printf '100 C HELLO.C\n100 \n100 HELLO\n100 \n' > kc.txt
    ./target/release/i8080 boot --cpu z80 --headless --keys kc.txt --until 'A>' hd.img
    ```

    → banner V3.09-22 + HI-TECH SOFTWARE + `hello, world`, ending at `A>`
    (the `--until` match counts only output after the keys are exhausted).
    Evidence: `sw05.txt`.
14. The 8080 stays an 8080: `./target/release/i8080 disk get hd.img
    HELLO.COM` (13,029 bytes, my run), then `./target/release/i8080 cpm
    HELLO.COM` — no `--cpu z80` — prints this instead (rc 0):

    ```
    This CP/M program requires a Z80 CPU.
    ```

    Evidence: `sw05.txt`.

## Step 6 — outcome 6: headless proofs, and errors are one line

15. The headless forms above ARE outcome 6: `i8080 basic --headless --keys
    keys.txt [work.img]` and `i8080 boot --cpu z80 --headless --keys
    keys.txt work.img` print the console output with no terminal and exit 0
    (steps 7, 8, 10 and 13 ran exactly these). A missing or invalid file
    anywhere gives exactly one error line and exit code 1, never a panic —
    real examples (my run, each rc 1):

    ```
    i8080: disk get: NOPE.COM: not in the image
    i8080: boot: missing.img: cannot read: No such file or directory (os error 2)
    i8080: cpm: README.md: not a .COM program (wrong file extension)
    ```

    Evidence: `sw06.txt`.

## Step 7 — the ZX Spectrum

16. `./target/release/i8080 spectrum --headless --frames 100 --screenshot
    /tmp/opencode/sp-boot.png` — the ROM's own boot screen: `python3
    checks/text.py /tmp/opencode/sp-boot.png` reads the bottom line
    `© 1982 Sinclair Research Ltd` (352x288, screen + border; the gate
    `./checks/sp01.sh` prints `sp01: PASS`).
17. Type and run BASIC headless: `./target/release/i8080 spectrum
    --headless --frames 600 --keys keys.txt --screenshot /tmp/opencode/sp-basic.png`
    (keys file: `<frame> <key> <press|release>`; `P` in K mode gives
    `PRINT`, SYMBOL SHIFT+P gives `"`): the program
    `10 PRINT "HELLO"` then `RUN` prints `HELLO` and the report
    `0 OK, 10:1` — `./checks/sp02.sh` prints `sp02: PASS`.
18. A tape loads at once (`i8080 spectrum game.tap`); snapshots resume:
    `./target/release/i8080 spectrum fixtures/z80test/z80test-1.2a/z80doc.tap
    --headless --frames 24000 --screenshot /tmp/opencode/sp-z80doc.png`
    ends with `Result: all tests passed.` (fetch the zip first:
    `curl -fsSL -o fixtures/z80test-1.2a.zip https://github.com/raxoft/z80test/releases/download/v1.2a/z80test-1.2a.zip`,
    then unzip into `fixtures/`); F2 saves a `.z80` next to the loaded file
    (or `snapshot.z80` in the cwd); `--graphics` draws real pixels.
    A missing file is one line, exit 1, e.g. `i8080: spectrum: nope.tap:
    cannot read: No such file or directory (os error 2)`.

## How to quit

19. **Ctrl-]** from anywhere — including mid-program (the game, the compile,
    BBC BASIC's `>`). The emulator leaves the terminal exactly as it was —
    cursor visible, echo on, prompt on a clean line; then `echo ok` prints
    `ok`. In BBC BASIC, `*BYE` leaves the emulator back at your shell — no
    `Ctrl-]` needed to get out. In the game list, Esc or q returns to the shell.

That is the whole goal: prove the 8080 side still works (1–5), run BBC BASIC
and keep a program on a disk (6–8), boot and read the 4 MB hard disk (9–11),
compile and run C with HI-TECH and watch the 8080 refuse it (12–14), prove it
all headless with one-line errors (15), the ZX Spectrum (16–18), and quit
with Ctrl-] leaving the terminal clean (19).

Quit with Ctrl-] from anywhere — the terminal comes back exactly as you left it.
