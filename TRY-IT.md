# TRY-IT — check this goal yourself

A guide for a person with no context: build `i8080`, then work through every
outcome of GOAL.md's "Success looks like" — the Z80 goal, v0.3.0. Every
command below was run against this repo on 2026-12-15 (release build,
fixtures fetched from the URLs in REFERENCES.md); the quoted output is the
real output, and each step names the evidence file under
`.git/openloop-evidence/` it should match. Quoted sign-on lines say
`i8080 0.3.0` — the version string comes from Cargo.toml; the rest is exact.

## What to install or build

- A stable Rust toolchain (rustup). From a checkout of this repo:

  ```sh
  cargo build --release -p i8080-cli
  ```

  This builds `./target/release/i8080` and assembles the game
  (`games/*.asm`) and the CP/M system tracks during the build. (Or install a
  published binary — README "Option A"; the v0.3.0 GitHub Release carries the
  `i8080-linux-x86_64` asset.)
- The CPU test programs are NOT in the repo (GOAL Constraints). The check
  scripts fetch them; to run the commands by hand, fetch into the gitignored
  `fixtures/` dir yourself:

  ```sh
  mkdir -p fixtures
  curl -fsSL -o fixtures/TST8080.COM https://altairclone.com/downloads/cpu_tests/TST8080.COM
  curl -fsSL -o fixtures/TST8080.ASM https://altairclone.com/downloads/cpu_tests/TST8080.ASM
  curl -fsSL -o fixtures/8080EXM.COM https://altairclone.com/downloads/cpu_tests/8080EXM.COM
  curl -fsSL -o fixtures/ZEXDOC.COM https://raw.githubusercontent.com/anotherlin/z80emu/master/testfiles/zexdoc.com
  curl -fsSL -o fixtures/ZEXALL.COM https://raw.githubusercontent.com/anotherlin/z80emu/master/testfiles/zexall.com
  # DUMP.ASM/DUMP.COM from the Digital Research source zip (http only — the
  # site's certificate is expired; DIRECTION.md ruling):
  curl -fsSL -o fixtures/cpm2-plm.zip http://www.cpm.z80.de/download/cpm2-plm.zip
  unzip -q -o fixtures/cpm2-plm.zip -d fixtures/cpm2-plm
  ```

- Shortcut: `./checks/z01.sh` … `./checks/z08.sh` run this goal's commands
  and print `zNN: PASS` (evidence: `.git/openloop-evidence/z01.txt` …
  `z08.txt`); `./checks/cpm01.sh` … `cpm09.sh` cover the 8080/CP-M
  regression steps below (`cpmNN: PASS`).

## Step 1 — nothing that works today breaks (outcome 1)

1. `./verify.sh` — the repo gate (fmt, build, clippy, all tests).
   See the last line: `verify: OK`.
2. The two 8080 verdicts under the default CPU (evidence:
   `.git/openloop-evidence/z02.txt`):

   ```sh
   ./target/release/i8080 cpm fixtures/TST8080.COM   # ends:  CPU IS OPERATIONAL
   ./target/release/i8080 cpm fixtures/8080EXM.COM   # ends:  Tests complete
   ```

   TST8080 prints `MICROCOSM ASSOCIATES 8080/8085 CPU DIAGNOSTIC` …
   ` CPU IS OPERATIONAL`; 8080EXM prints a `  PASS! crc is:` line per group
   and ends `Tests complete`.
3. The assembler still reproduces the reference byte for byte:
   `./target/release/i8080 asm fixtures/TST8080.ASM -o /tmp/opencode/tst.bin`
   then `cmp -n $(stat -c %s /tmp/opencode/tst.bin) /tmp/opencode/tst.bin
   fixtures/TST8080.COM` — silent (1478 bytes, identical over the output
   length). Evidence: `z02.txt`.
4. The game still opens: bare `./target/release/i8080` in a terminal shows
   the game list — matches
   `.git/openloop-evidence/ux/M15-1214-2209-Release-play-a-fresh-tester/01-noargs-list.txt`
   (`SPACE INVADERS — game list`, `↑/↓ choose   Enter play   Esc or q quit`).
   Enter plays `invaders.bin`; `q`/Esc returns to the shell.

## Step 2 — ZEXDOC on the Z80 quick runner (outcome 2)

5. `./target/release/i8080 cpm --cpu z80 fixtures/ZEXDOC.COM` — prints the
   banner `Z80 instruction exerciser`, then all 67 test lines ending `  OK`,
   then `Tests complete`; no line shows `ERROR **** crc expected:` (about
   40 s). Evidence: `.git/openloop-evidence/z03.txt` — its tail ends
   `ld (<bc,de>),a................  OK` … `Tests complete`.

## Step 3 — ZEXALL on the Z80 quick runner (outcome 3)

6. `./target/release/i8080 cpm --cpu z80 fixtures/ZEXALL.COM` — the same
   screen: banner, all 67 lines `  OK`, then `Tests complete` (ZEXALL checks
   all eight flag bits, mask FFh). Evidence: `z04.txt`.

## Step 4 — from the real prompt (outcome 4)

7. Make a disk and put both exercisers on it — both silent, exit 0:

   ```sh
   ./target/release/i8080 mkdisk --force /tmp/opencode/z.img
   ./target/release/i8080 disk put /tmp/opencode/z.img fixtures/ZEXDOC.COM fixtures/ZEXALL.COM
   ./target/release/i8080 disk ls /tmp/opencode/z.img
   ```

   The `disk ls` lists `ZEXDOC.COM` and `ZEXALL.COM` beside the system
   tracks. Evidence: `z07.txt` (the same mkdisk/put lines).
8. Interactive boot in a terminal: `./target/release/i8080 boot --cpu z80
   /tmp/opencode/z.img` — row 1 is the sign-on `64K CP/M 2.2 i8080 0.3.0`
   (evidence `.../02-boot-prompt.txt`), then `A>`. Type `ZEXDOC` + Enter:
   the same screen as step 5 — banner, 67 `  OK` lines, `Tests complete` —
   and it returns to a bare `A>` (evidence `.../03-zexdoc-done.txt`);
   `ZEXALL` the same (`.../04-zexall-done.txt`). CP/M itself (8080 code)
   runs unchanged on the Z80: on a stock system disk `DIR` lists
   `A: PIP      COM : ED       COM : ASM      COM : LOAD     COM` … and
   `TYPE ZZZ.NNN` prints `NO FILE` (evidence `cpm04.txt`).

## Step 5 — the 8080 stays an 8080 (outcome 5)

9. `./target/release/i8080 cpm fixtures/ZEXDOC.COM` — without `--cpu z80`
   the 8080 cannot run ZEXDOC: the screen garbles right after the banner
   and never reaches all 67 `OK` lines and `Tests complete` (the gate judges
   the partial output by that rule — completing would mean the "8080"
   stopped being an 8080). Evidence: `z06.txt`.

## Step 6 — headless proof, no terminal (outcome 6)

10. Script the same flow with a keys file (one line per key event: delay in
    ms, a space, the text; an empty text line is Enter):

    ```sh
    printf '100 DIR\n100 \n100 TYPE ZZZ.NNN\n100 \n100 ZEXDOC\n100 \n' > /tmp/opencode/k.txt
    ./target/release/i8080 boot --cpu z80 --headless --keys /tmp/opencode/k.txt --until 'A>' /tmp/opencode/z.img
    ```

    It prints the console output with no terminal: the sign-on `64K CP/M
    2.2 i8080 0.3.0`, then `A>`, the `DIR` listing, `NO FILE`, then the
    ZEXDOC screen ending `Tests complete` and a final bare `A>` — the
    `--until 'A>'` match counts only output after the last key event, so
    reaching it proves the return to the prompt. Evidence: `z07.txt` (runs
    ZEXDOC and ZEXALL this way; each rc 0, banner + 67 `  OK` +
    `Tests complete` + `A>`).

## Step 7 — CP/M's own tools still work (outcome 1, existing checks)

11. Put the DRI source (`DUMP.ASM` from the cpm2-plm zip) on a disk and
    work it at the prompt:

    ```sh
    (cd fixtures/cpm2-plm && ../../target/release/i8080 disk put /tmp/opencode/cpm.img DUMP.ASM)
    printf '100 ASM DUMP\n100 \n100 LOAD DUMP\n100 \n100 DUMP DUMP.COM\n100 \n' > /tmp/opencode/k.txt
    ./target/release/i8080 boot --headless --keys /tmp/opencode/k.txt --until 'A>' /tmp/opencode/cpm.img
    ```

    You should see `END OF ASSEMBLY` after `ASM DUMP`, `RECORDS WRITTEN 03`
    after `LOAD DUMP`, hex lines like `0000 21 00 00 39 22 15 02 31 57 02
    ...` after `DUMP DUMP.COM`; `disk get` extracts the file back to the
    host unchanged. Evidence: `cpm06.txt`; `./checks/cpm06.sh` →
    `cpm06: PASS`.

## Step 8 — what you write to a disk stays (outcome 1, existing checks)

12. Write a file with CP/M's own ED and read it back after a reboot:

    ```sh
    printf '100 ED NOTE.TXT\n100 \n100 I\n100 \n100 written under ED, survives reboot\n100 \n100 ^Z\n100 \n100 E\n100 \n' > /tmp/opencode/k.txt
    ./target/release/i8080 boot --headless --keys /tmp/opencode/k.txt /tmp/opencode/cpm.img
    printf '100 TYPE NOTE.TXT\n100 \n' > /tmp/opencode/k.txt
    ./target/release/i8080 boot --headless --keys /tmp/opencode/k.txt /tmp/opencode/cpm.img
    ```

    The second boot prints `WRITTEN UNDER ED, SURVIVES REBOOT` (uppercased
    because the ED command was upper-case `I`), and `disk get` returns the
    same text on the host. Evidence: `cpm07.txt`; `./checks/cpm07.sh` →
    `cpm07: PASS`.

## Step 9 — work at `A>` in your terminal, and how to quit

13. Type CP/M commands exactly as on the real system; Ctrl-C at the start of
    a line warm-boots CP/M back to a fresh `A>` (evidence `cpm04.txt`).
14. **Quit: press Ctrl-]** (from anywhere, including mid-program). The
    emulator leaves the terminal exactly as it was — cursor visible, echo
    on, prompt on a clean line; then `echo ok` prints `ok` (the stty
    before/after comparison in `cpm04.txt`).

That is the whole goal: build and prove the 8080 side (1–4), run ZEXDOC and
ZEXALL on the Z80 core in the quick runner (5–6), from the real `A>` prompt
(7–8), keep the 8080 an 8080 (9), prove it all headless (10), keep CP/M's
tools and the disk working (11–12), and quit with Ctrl-] leaving the
terminal clean (13–14).

Quit with Ctrl-] from anywhere — the terminal comes back exactly as you left it.
