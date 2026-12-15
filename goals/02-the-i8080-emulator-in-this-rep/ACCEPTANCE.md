# ACCEPTANCE — Z80 CPU for the i8080 emulator (quick runner + CP/M machine)

Targets (the files this goal refers to; there is no roms/ dir and no reference images [known: ls, fixtures listing]):
- ZEXDOC.COM / ZEXALL.COM — CP/M Z80 instruction exercisers (F. D. Cringle, 1994, GPL v2+), loaded at 0100h, print via BDOS 9/2; fetched from the anotherlin/z80emu testfiles URLs in REFERENCES.md, 8704 bytes each, never committed [known: REFERENCES.md, GOAL.md L21, L38].
- cpm.img — CP/M 2.2 disk image built by `i8080 disk put` from cpm/*.ASM sources (OS2CCP.ASM, OS3BDOS.ASM, BIOS.ASM, CBIOS.ASM live in cpm/) [known: ls cpm]; sample built images like fixtures/cpm07.img exist [known: ls].
- TST8080 — Microcosm Associates 8080/8085 CPU diagnostic under CP/M; pass line `CPU IS OPERATIONAL`; fixtures/TST8080.ASM and .PRN are committed, the .COM is fetched at check time [known: fixtures head + ls].
- 8080EXM.COM — CPU exerciser with built-in CRCs, committed at fixtures/8080EXM.COM; must still pass every group [known: ls].
- keys.txt — headless key-file format from the CP/M goal (one event per line); examples fixtures/cpm05-keys.txt, cpm09-keys.txt [known: ls].
- games/invaders.bin and the 8080 assembler — must keep working unchanged [known: ls, GOAL.md L11].
- No ROMs and no reference images are named by this goal; all evidence is terminal text [known: ls, GOAL.md].

Milestone ladder (each line is one runnable thing added on top of the previous; none needs the whole product):
M1: The flag exists: `i8080 --help` prints `--cpu` with values `8080` and `z80`; an unknown value (`i8080 cpm --cpu ppc ...`) gives a one-line error naming both values and exit code 1. Check: run both, read output/`echo $?`.
M2: Default 8080 is untouched: `i8080 cpm TST8080.COM` prints `CPU IS OPERATIONAL`, `8080EXM` ends all groups passing + `Tests complete`, and the assembler/game/existing checks (verify.sh, checks/) still pass. Check: fetch fixtures, run each, compare to GOAL.md L11 quoted strings.
M3: Quick runner on Z80: `i8080 cpm --cpu z80 ZEXDOC.COM` prints the banner `Z80 instruction exerciser`, then 67 group-name lines dot-padded ending `  OK`, then `Tests complete`; no line shows `ERROR **** crc expected:` [known: GOAL.md L12; per-group names and dot layout from memory of Cringle's program]. Check: run, then `grep -c "  OK"` → 67.
M4: Same screen for ZEXALL (checks all 8 flag bits): `i8080 cpm --cpu z80 ZEXALL.COM` → 67 `OK` + `Tests complete` [known: GOAL.md L13]. Check: same as M3.
M5: From the real CP/M prompt: `i8080 disk put cpm.img ZEXDOC.COM ZEXALL.COM`, `i8080 boot --cpu z80 cpm.img`, then typing `ZEXDOC` (Enter) at `A>` shows the M3 screen and returns to `A>`; same for `ZEXALL`; CP/M itself runs on the Z80 unchanged [known: GOAL.md L6, L14; A> prompt text from memory]. Check: run in a terminal or with checks/pty_drive.py style harness.
M6: The 8080 stays an 8080: `i8080 cpm ZEXDOC.COM` with no flag does NOT end with all 67 `OK` + `Tests complete` [known: GOAL.md L15]. Check: run and diff against the M3 screen.
M7: Headless proof of M5: `i8080 boot --cpu z80 --headless --keys keys.txt cpm.img` prints the console output with no terminal [known: GOAL.md L16]. Check: run and diff against M5's transcript.
M8: Done state: CI on push/PR (build, tests, clippy, fmt; downloads ZEXDOC.COM/ZEXALL.COM from source URLs, runs outcomes 1–5 headless); `v*` tag builds linux x86_64 binary + GitHub Release with the CHANGELOG section as notes; README gains a Z80 section pointing to download URLs (not the files). Check: read .github/workflows/, README.md; tag == Cargo.toml version [known: GOAL.md L29–31].

Ground truth outside the code:
- REFERENCES.md URLs: Zilog UM0080 PDF, Sean Young's z80-documented.pdf, and the zexdoc/zexall .z80 sources + .com binaries (8704 bytes each) [known]. Flag masks: ZEXDOC C7h, ZEXALL FFh; 67 groups; lines end LF CR; final jump to 0000h [known: GOAL.md L21].
- TST8080.PRN gives expected bytes per source line; expected pass strings are quoted verbatim in GOAL.md [known: fixtures, GOAL.md L11].
- Interrupt behavior (IM 0/1/2 maskable, NMI to 0066h) is proven only by unit tests — CP/M raises none [known: GOAL.md L19]; no external interrupt test vector exists in repo [known: ls].
- Z80 vs 8080 flag differences (bit 1 N, bits 3/5 copies, P/V after arithmetic) per UM0080/Young's paper; URLs only, files not in repo [known: GOAL.md L20, REFERENCES.md].
- The games/invaders.bin appearance ground truth is the previous goal's reference PNGs (fixtures/m12-*.png), untouched by this goal [known: ls fixtures].
