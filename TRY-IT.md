# TRY-IT — check this goal yourself

A guide for a person with no context: build `i8080`, then work through every
outcome of GOAL.md's "Success looks like". Every command below was run
against the repo at v0.2.0; the quoted output is the real output, and each
step names the evidence file under `.git/openloop-evidence/` it should match.
Quoted sign-on lines say `i8080 0.2.0` — your version string comes from
Cargo.toml; the rest is exact.

## What to install or build

- A stable Rust toolchain (rustup). From a checkout of this repo:

  ```sh
  cargo build --release -p i8080-cli
  ```

  This builds `./target/release/i8080` and assembles the game
  (`games/*.asm`) and the CP/M system tracks during the build. (Or install a
  published binary — README "Option A"; use the built one here either way.)
- The CPU test programs are NOT in the repo (GOAL Constraints). The check
  scripts fetch them; to run the commands by hand, fetch into the gitignored
  `fixtures/` dir yourself:

  ```sh
  mkdir -p fixtures
  curl -fsSL -o fixtures/TST8080.COM https://altairclone.com/downloads/cpu_tests/TST8080.COM
  curl -fsSL -o fixtures/TST8080.ASM https://altairclone.com/downloads/cpu_tests/TST8080.ASM
  curl -fsSL -o fixtures/8080EXM.COM https://altairclone.com/downloads/cpu_tests/8080EXM.COM
  curl -fsSL -o fixtures/8080PRE.COM https://altairclone.com/downloads/cpu_tests/8080PRE.COM
  curl -fsSL -o fixtures/CPUTEST.COM https://altairclone.com/downloads/cpu_tests/CPUTEST.COM
  # DUMP.ASM/DUMP.COM from the Digital Research source zip (http only — the
  # site's certificate is expired; DIRECTION.md ruling):
  curl -fsSL -o fixtures/cpm2-plm.zip http://www.cpm.z80.de/download/cpm2-plm.zip
  unzip -q -o fixtures/cpm2-plm.zip -d fixtures/cpm2-plm
  ```

- Shortcut for steps 1–15: `./checks/cpm01.sh` … `./checks/cpm09.sh` run the
  same commands, fetch the fixtures themselves, and print
  `cpmNN: PASS` (evidence: `.git/openloop-evidence/cpm01.txt` … `cpm09.txt`).

## Step 1 — nothing that works today breaks (outcome 1)

1. `./verify.sh` — the repo gate (fmt, build, clippy, all tests).
   See the last line: `verify: OK`.
2. The four CPU test programs under the quick runner (release build; 8080EXM
   takes ~11 s):

   ```sh
   ./target/release/i8080 cpm fixtures/TST8080.COM   # ends:  CPU IS OPERATIONAL
   ./target/release/i8080 cpm fixtures/8080PRE.COM   # ends:  8080 Preliminary tests complete
   ./target/release/i8080 cpm fixtures/CPUTEST.COM   # ends:  CPU TESTS OK
   ./target/release/i8080 cpm fixtures/8080EXM.COM   # ends:  Tests complete
   ```

   Evidence: `.git/openloop-evidence/cpm01.txt` (TST8080 under `cpm`), CI's
   `cpm` job runs all four.
3. The game still builds and plays: `./target/release/i8080` in a terminal
   shows the game list — matches
   `.git/openloop-evidence/ux/M10-1213-1712-Release-play-a-fresh-tester/01-start-gamelist.txt`
   ("SPACE INVADERS — game list", `↑/↓ choose   Enter play   Esc or q quit`).
   Enter plays `invaders.bin`; `q` returns to the list, `q`/Esc there returns
   to the shell with a clean prompt (evidence `02-after-esc.txt`).

## Step 2 — the assembler reads Digital Research source (outcome 2)

4. `./target/release/i8080 asm fixtures/TST8080.ASM -o /tmp/opencode/tst.bin`
   then `cmp -n $(stat -c %s /tmp/opencode/tst.bin) /tmp/opencode/tst.bin fixtures/TST8080.COM`
   — silent (1478 bytes identical over the output length).
   Evidence: `.git/openloop-evidence/cpm02.txt`.
5. `./target/release/i8080 asm fixtures/cpm2-plm/DUMP.ASM -o /tmp/opencode/dump.bin`
   — writes 343 bytes; then
   `cmp -n 275 /tmp/opencode/dump.bin fixtures/cpm2-plm/DUMP.COM` — silent
   (first 275 bytes byte-identical; the zip's DUMP.COM is internally
   inconsistent beyond byte 275, so that region is not a ground truth —
   PLAN M2 ruling, NOTES.md). Evidence: `cpm02.txt`.

## Step 3 — make a disk and boot to `A>` (outcome 3)

6. `./target/release/i8080 mkdisk /tmp/opencode/cpm.img` — silent, exit 0;
   `stat -c %s /tmp/opencode/cpm.img` shows `256256`. Run it again without
   `--force`:

   ```
   i8080: mkdisk: /tmp/opencode/cpm.img: image exists (use --force to replace)
   ```

   one line, exit 1, image untouched. Evidence: `cpm03.txt`.
7. Boot headless (outcome 7's mechanism — one line per key event: delay in ms,
   a space, the text; an empty text line is Enter; `^C`/`^Z`/`^]` are control
   keys). Create the keys file:

   ```sh
   printf '100 DIR\n100 \n100 TYPE ZZZ.NNN\n100 \n' > /tmp/opencode/k.txt
   ./target/release/i8080 boot --headless --keys /tmp/opencode/k.txt --until 'A>' /tmp/opencode/cpm.img
   ```

   You should see, in order:

   ```
   64K CP/M 2.2 i8080 0.2.0

   A>DIR
   A: PIP      COM : ED       COM : ASM      COM : LOAD     COM
   A: STAT     COM : DDT      COM : DUMP     COM : SUBMIT   COM
   A: XSUB     COM
   A>TYPE ZZZ.NNN
   NO FILE
   A>
   ```

   Evidence: `.git/openloop-evidence/cpm04.txt`; the same screen from the
   interactive tmux play: `.git/openloop-evidence/ux/M10-1213-1712-Release-play-a-fresh-tester/07-after-DIR.txt`
   and `08-type-missing.txt`.

## Step 4 — the test programs run from the real prompt (outcome 4)

8. `./target/release/i8080 disk put /tmp/opencode/cpm.img fixtures/TST8080.COM fixtures/8080EXM.COM`
   — silent, exit 0. Then headless with keys `printf '100 TST8080\n100 \n' > /tmp/opencode/k.txt`
   and the same `boot --headless --keys ... --until 'A>'` command:

   ```
   A>TST8080
   MICROCOSM ASSOCIATES 8080/8085 CPU DIAGNOSTIC
    VERSION 1.0  (C) 1980

    CPU IS OPERATIONAL
   A>
   ```

   Evidence: `cpm05.txt`; interactive: `.../13-after-TST8080.txt`.
9. Keys `printf '100 8080EXM\n100 \n'`, `--until 'Tests complete'` (~46 s):
   a `PASS! crc is:...` line per group, ending `Tests complete`.
   Evidence: `cpm05.txt` (all 27 groups PASS).

## Step 5 — CP/M's own tools work (outcome 5)

10. Put the source and assemble/load/dump it at the prompt:

    ```sh
    (cd fixtures/cpm2-plm && ../../target/release/i8080 disk put /tmp/opencode/cpm.img DUMP.ASM)
    printf '100 ASM DUMP\n100 \n100 LOAD DUMP\n100 \n100 DUMP DUMP.COM\n100 \n' > /tmp/opencode/k.txt
    ./target/release/i8080 boot --headless --keys /tmp/opencode/k.txt --until 'A>' /tmp/opencode/cpm.img
    ```

    You should see `END OF ASSEMBLY` after `ASM DUMP`,
    `RECORDS WRITTEN 03` after `LOAD DUMP`, and hex lines like
    `0000 21 00 00 39 22 15 02 31 57 02 ...` after `DUMP DUMP.COM`.
    Evidence: `cpm06.txt`.
11. `./target/release/i8080 disk get /tmp/opencode/cpm.img DUMP.COM -o /tmp/opencode/dump-got.com`
    — 384 bytes; `cmp -n 275 /tmp/opencode/dump-got.com fixtures/cpm2-plm/DUMP.COM`
    is silent (matches the shipped DUMP.COM the same way as step 5, per the
    M2 ruling). Evidence: `cpm06.txt`.

## Step 6 — what you write to a disk stays (outcome 6)

12. Write a file with CP/M's own ED and quit with Ctrl-] (headless):

    ```sh
    printf '100 ED NOTE.TXT\n100 \n100 I\n100 \n100 written under ED, survives reboot\n100 \n100 ^Z\n100 \n100 E\n100 \n100 ^]\n' > /tmp/opencode/k.txt
    ./target/release/i8080 boot --headless --keys /tmp/opencode/k.txt /tmp/opencode/cpm.img
    ```

    Ends at `A>` with exit 0 (Ctrl-] quit cleanly). Evidence: `cpm07.txt`.
13. Boot again, keys `printf '100 TYPE NOTE.TXT\n100 \n'`:

    ```
    A>TYPE NOTE.TXT
    WRITTEN UNDER ED, SURVIVES REBOOT
    ```

    The line comes back uppercased because the ED command was upper-case `I` —
    DRI ED translates following data when its command is upper case (ED.PLM
    `TRANSLATE = UPPER OR NOT T`; DIRECTION run #14 ruling). Lower-case `i`
    stores as typed (verified in `fix_typed_case`). Evidence: `cpm07.txt`.
14. `./target/release/i8080 disk get /tmp/opencode/cpm.img NOTE.TXT -o /tmp/opencode/note.txt`
    — the host copy: `xxd` shows `5752 4954 ... 540d 0a`
    (`WRITTEN UNDER ED, SURVIVES REBOOT` + CR LF, no ^Z padding).
    Evidence: `cpm07.txt`; the put/get round-trip of a host file diffs clean
    (`cpm08.txt`, `.../11-disk-put-ls-get.txt`).

## Step 7 — the disk tool, and errors (outcome 7's tool clause)

15. `./target/release/i8080 disk ls /tmp/opencode/cpm.img` — lists every file
    (PIP.COM … NOTE.TXT), exit 0. A missing file gives one line and exit 1:

    ```
    i8080: disk get: NOPE.COM: not in the image
    ```

    Evidence: `cpm08.txt`; `.../16-bad-file-error.txt`. Also `./checks/cpm08.sh`
    lists a real 22srcimg.zip disk (fetched over http per DIRECTION ruling).

## Step 8 — work at `A>` in your terminal, and how to quit

16. Interactive boot: `./target/release/i8080 boot /tmp/opencode/cpm.img` —
    sign-on then `A>` (evidence `.../06-boot-fresh-A.txt`). Type CP/M commands
    exactly as on the real system.
    - Backspace erases visibly: type `QQ` then Backspace → `A>Q` (the fix's
      own check; evidence `.../15-backspace-probe.txt`).
    - Ctrl-C at the start of a line warm-boots CP/M back to a fresh `A>`
      (evidence `.../14-after-ctrl-c.txt`, `cpm04.txt`).
17. **Quit: press Ctrl-]** (from anywhere, including mid-program). The
    emulator leaves the terminal exactly as it was — cursor visible, echo on,
    prompt on a clean line; then `echo ok` prints `ok`
    (evidence `.../09-after-ctrl-right.txt`, `.../10-shell-ok.txt`; re-run
    interactively: tmux 100x40, boot, `QQ`+Backspace → `A>Q`, Ctrl-C → `A>`,
    Ctrl-] → shell prompt, `echo ok` → `ok`).

That is the whole goal: build, prove old behaviour (1–3), assemble real DRI
source (4–5), boot the real CP/M 2.2 (6–7), run the test programs and CP/M's
own tools from `A>` (8–11), keep what you write across reboots (12–14), and
quit with Ctrl-] leaving the terminal clean (15–17).
