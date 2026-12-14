# ACCEPTANCE — goal: real CP/M 2.2 boots and is used in the i8080 terminal

## (1) What the goal names
- The repo's i8080 emulator (crates i8080-core/asm/cli): 8080 CPU emulation, `i8080 cpm` test runner, `i8080 asm` assembler, Space Invaders game (`play`/bare `i8080`) — all must keep working [known: repo layout, GOAL.md].
- CPU test programs, not committed, fetched from altairclone.com: TST8080.COM (Microcosm 8080 diagnostic; pass = "CPU IS OPERATIONAL"), TST8080.ASM + TST8080.PRN (its source and per-line expected bytes for the assembler check), 8080EXM.COM (exerciser; "PASS!" per group, ends "Tests complete"), CPUTEST.COM (SuperSoft Diagnostics II; "CPU TESTS OK"), 8080PRE.COM ("8080 Preliminary tests complete") [known: REFERENCES.md, fixtures/ listing, xxd headers].
- Digital Research files, external downloads — no *.zip exists in the repo [known: find/ls]: cpm2-plm.zip (OS2CCP.ASM, OS3BDOS.ASM, CBIOS.ASM, DUMP.ASM + DUMP.COM assembler ground truth), cpm22-b.zip (PIP, ED, ASM, LOAD, STAT, DDT, DUMP, SUBMIT, XSUB .COMs put on every new disk), 22srcimg.zip (two real 256,256-byte 8" IBM 3740 images, directory at track 2, test data for `disk` tool and drive B:) [known: REFERENCES.md].
- cpm.img: a 256,256-byte 8" IBM 3740 image made by `i8080 mkdisk` (2 system tracks with CCP/BDOS/BIOS, tools as files); never committed [known: GOAL.md].
- No roms/ directory exists [known]. Existing reference screenshots for game checks: fixtures/m12-p0..p6.png, m12-cref.png (contents not examined) [known: ls].

## (2) Milestone ladder (each builds on the previous)
M1: Old behaviour intact — `./verify.sh` passes fmt/build/test/clippy; `i8080 cpm fixtures/TST8080.COM` ends with "CPU IS OPERATIONAL" [known: verify.sh, REFERENCES.md].
M2: Assembler reads Digital Research source — `i8080 asm fixtures/TST8080.ASM out` gives bytes identical to fixtures/TST8080.COM over the length of its output; later DUMP.ASM output matches a DUMP.COM prefix, rest is 128-byte record padding [known: GOAL.md, fixtures xxd].
M3: `i8080 mkdisk cpm.img` creates a 256,256-byte file (`stat -c %s`); rerunning without `--force` gives a one-line error, exit code 1 [known: GOAL.md].
M4: `i8080 boot cpm.img` shows a one-line sign-on ("64K CP/M 2.2" + emulator version), then prompt `A>`; `DIR` lists the tools in `A: PIP      COM : ED       COM` format; `TYPE X` on missing file prints `NO FILE`; Ctrl-C warm-boots back to `A>`; Ctrl-] exits leaving cursor visible, echo on, clean line; headless check `i8080 boot --headless --until 'A>' cpm.img` [known: GOAL.md].
M5: Programs run from the prompt — `i8080 disk put cpm.img TST8080.COM 8080EXM.COM`, then at `A>`: `TST8080` prints "CPU IS OPERATIONAL" and returns to `A>`; `8080EXM` prints "PASS!" per group and ends "Tests complete" [known: GOAL.md, REFERENCES.md].
M6: CP/M's own tools work — at `A>`: `ASM DUMP`, `LOAD DUMP`, `DUMP DUMP.COM` prints its hex; produced DUMP matches shipped DUMP.COM (prefix, rest padding) [known: GOAL.md].
M7: Persistence — `ED NOTE.TXT`, type a line, Ctrl-Z, `E`; quit with Ctrl-]; boot again; `TYPE NOTE.TXT` shows the line; `i8080 disk get cpm.img NOTE.TXT` gives same text on host; data written survives a killed emulator (writes hit the file when the sector is written) [known: GOAL.md].
M8: Host disk tool on real images — `i8080 disk ls cpm.img` and against a 22srcimg.zip image list files; `disk put`/`disk get` move files without booting; missing/invalid file = one-line error, exit code 1 [known: GOAL.md].
M9: "Done" — CI on push/PR builds, tests, clippy, fmt, downloads the four CPU tests, boots fresh image headless and proves outcomes M4–M7; a `v*` tag publishes a linux x86_64 GitHub Release with the CHANGELOG section as notes, tag = Cargo.toml version; README gains a CP/M section (make disk, boot, keys Ctrl-C/Backspace/Ctrl-], file transfer) [known: GOAL.md].

## (3) Ground truth outside the code
- In-repo fixtures/ [known: ls + xxd]: TST8080.COM starts `c3 b2 01` + "MICROCOSM ASS"; 8080EXM.COM starts `c3 13 01` + zeros; CPUTEST.COM starts `3e 02 3c ea 00 30 ...`; 8080PRE.COM starts `3e 01 fe 02 ca 00 00 ...`; TST8080.ASM has the MICROCOSM (C) 1980 header; TST8080.PRN = expected bytes per source line.
- Expected pass strings per program: REFERENCES.md [known].
- External: the three zips above, Intel 8080/8085 manual and CP/M 2.2 manual PDFs, superzazu README with verbatim passing outputs — URLs in REFERENCES.md; none of these files are present in the repo [known].
- Unverified here: whether the zip contents match GOAL.md's descriptions (not downloaded), and the m12-*.png image contents [unsure].
