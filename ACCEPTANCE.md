# ACCEPTANCE.md — is the GOAL really met? (from GOAL.md + repo inspection; [known]=read/run here, [mem]=general knowledge)

Target: the `i8080` Rust CLI (i8080-core/asm/cli, Cargo 0.3.0) gains, on its Z80 mode, BBC BASIC, a z80pack
4 MB CP/M hard disk and HI-TECH C, while everything older keeps working [known].
Programs/inputs named: BBC BASIC (Z80) v5.00 by R.T. Russell (BBCZ80 repo `bin/cpm/BBCBASIC.COM`, 18944 B per
REFERENCES.md:5) — not yet in the repo: `grep -rli bbc` hits only GOAL/REFERENCES/goals [known]. CP/M 2.2 tools
cpm/tools/{PIP,ED,ASM,LOAD,STAT,DDT,DUMP,SUBMIT,XSUB}.COM, committed, embedded via `include_bytes!` in
i8080-cli/src/mkdisk.rs [known]. HI-TECH C v3.09 CP/M-80 (C309-22.COM as C.COM, CPP/P1/CGEN/OPTIM/ZAS/LINQ,
CRTCPM.OBJ, LIBC.LIB, *.H; fetched, never committed) [known]. HELLO.C = `main() { printf("hello, world\n"); }`;
cpmtools diskdefs `z80pack-hd`/`ibm-3740` as independent image readers [known]. Existing test programs:
fixtures/TST8080.COM 1536 B, ZEXDOC.COM & ZEXALL.COM 8704 B, 8080EXM.COM 4608 B, 8080PRE.COM 1024 B,
CPUTEST.COM 19200 B, games/invaders.bin 2659 B; `xxd -l 8 fixtures/TST8080.COM` → `c3 b2 01 4d 49 43 52 4f`
(JMP, "MICRO…") [known]. No reference images are named by this goal [known].
M1: old behaviour intact — `./verify.sh` ends `verify: OK`; `./checks/cpm01.sh` … `cpm09.sh` each print `<name>: PASS`
(TST8080 says "CPU IS OPERATIONAL", invaders plays, 8" disk boots); zero BBC/hd code yet [known = CHECKS.md].
M2: `i8080 basic` starts BBC BASIC with no CP/M prompt: black screen, white text, sign-on
`BBC BASIC (Z80) Version 5.00` + `(C) Copyright R.T.Russell 2025`, then `>` [look = mem]; type `10 FOR I=1 TO 3`/
`20 PRINT I*I`/`30 NEXT`/`RUN` → `1`,`4`,`9`; `LIST` echoes; the exit command `*BYE` (OSCLI — the unmodified COM has no bare `BYE` keyword, it answers "Mistake"; DIRECTION ruling) → clean shell prompt. Check:
`i8080 basic --headless --keys <(printf '100 10 FOR I=1 TO 3\n100 \n100 20 PRINT I*I\n100 \n100 30 NEXT\n100 \n100 RUN\n100 \n100 LIST\n100 \n100 *BYE\n100 \n')` contains sign-on,
1 4 9, the three LIST lines [known = GOAL's expected output; keys are GOAL outcome 6's `<delay-ms> <text>` format; the operative gate is `./checks/sw02.sh`].
M3: persistence — `i8080 basic work.img`, `SAVE "SQUARES"`, `*BYE`, restart, `LOAD "SQUARES"`, `RUN` prints 1/4/9
again; `i8080 disk ls work.img` lists `SQUARES.BBC` (auto-extension per BBC manual) [known]; without an image a
one-line warning that saves are lost on exit [known = GOAL].
M4: hard disk — `i8080 mkdisk --hd work.img` writes 4,177,920 B (128B×128sec×255trk); `i8080 boot --cpu z80
work.img` shows sign-on then `A>` (CP/M loaded by emulator; [mem] `DIR` = FD/bytes two-column table); `STAT`
reports ~4 MB free; `cpmls -f z80pack-hd work.img` lists exactly the same files as `i8080 disk ls` [known = GOAL];
any other image size → one-line error, exit 1, no panic.
M5: HI-TECH C — `disk put` compiler + HELLO.C, boot, `C HELLO.C` shows `Hi-Tech C Compiler (CP/M-80) V3.09-…`
sign-on then `A>`; `HELLO` prints `hello, world`; `i8080 cpm HELLO.COM` on the 8080 prints
`This CP/M program requires a Z80 CPU.` instead [known = GOAL].
M6: headless evidence — `--headless --keys keys.txt` runs of M2–M5 print the console output without a terminal;
missing/invalid file anywhere → exactly one error line, exit 1, never a panic [known = CHECKS.md pattern].
M7: delivery — CI (build/tests/clippy/fmt + cpmtools + HI-TECH download + outcomes 1–5 headless) green on push/PR;
`v*` tag builds linux x86_64, publishes release with CHANGELOG notes, tag == Cargo.toml version; README gains
`basic`, hard-disk and HI-TECH C sections [known = GOAL "Done means"]. Ruling (twentieth lead run, 2026-12-16): the tag/publish half of this milestone is a person's action (a pushed tag and a published release exist only after a person merges), so it is proven locally instead — CHECKS.md `release-local-proof` (one-voice state, release.yml exists and parses, a local release build prints the manifest's version, the gate's regression suite + verify green) — and the merge-gated `./checks/cpm09.sh` check is retired there, superseded by that proof; the gate itself stands, and after OpenLoop's release merge places v0.4.0 it is the operative release check (must exit 0, fixing only the defects it names, strictly stronger).
Ground truth outside the code [known = URLs/quotes in REFERENCES.md]: rtrussell/BBCZ80 (BBCBASIC.COM, licence.txt,
MAIN.Z80 sign-on strings, DIST.Z80 BDOS-0005h/Z80/CP/M-2.2 facts); bbcbasic.co.uk CP/M manual (.BBC rule);
agn453/HI-TECH-Z80-C README + dist/ (sign-on, `0:A:CPP` sessions, Z80-check message); udo-munk/z80pack
bios.asm (HDBLK geometry); lipro-cpm4l/cpmtools diskdefs; fixtures/ binaries are real reference programs.
