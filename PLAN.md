# Plan — Z80 CPU for the i8080 emulator (quick runner + CP/M machine)

Plan order: walking skeleton (M1), early increments ([checks], [devops]), MVP — a real
program runs on the Z80 (M2–M8), deepen correctness and completeness (M9–M13), polish and
exact conformance (M14), release play last (M15). Item labels follow plan order; M1 is the
first item a session works on. The walking skeleton and the MVP are ACCEPTANCE.md's first
milestones (M1 and M2–M3), not work before them. Each `- [ ]` item is one milestone a
person can see or run, with the one shell command that proves it in `(check: ...)`; a
session works on its item until that check passes and may take several sessions.

## 1. Walking skeleton — the `--cpu` flag lives end to end (ACCEPTANCE M1)

- [x] M1 The flag is live from the command line to the screen: `i8080 --help` names `--cpu` with its two values `8080` and `z80`; an unknown value (`i8080 cpm --cpu ppc ...`) gives a one-line error naming both values and exit code 1; and the core-selection path is live end to end — `i8080 cpm --cpu z80 fixtures/TST8080.COM` already runs a program from i8080-cli's parser into i8080-core's CPU (the Z80 core starts as the 8080 step loop, so 8080 code runs unchanged; Z80-only execution arrives in the M3–M7 rungs). i8080-asm, games/ and cpm/ are untouched by this goal and stay green (M2 guards them). (check: cargo build -q -p i8080-cli --release && mkdir -p fixtures && (test -f fixtures/TST8080.COM || curl -fsSL https://altairclone.com/downloads/cpu_tests/TST8080.COM -o fixtures/TST8080.COM) && ./target/release/i8080 --help | grep -q -- '--cpu' && ./target/release/i8080 --help | grep -Eq '8080.*z80' && { ./target/release/i8080 cpm --cpu ppc README.md >/tmp/z01err.txt 2>&1; test $? -eq 1; } && wc -l </tmp/z01err.txt | grep -qx 1 && grep -Eq '8080.*z80' /tmp/z01err.txt && ./target/release/i8080 cpm --cpu z80 fixtures/TST8080.COM | tail -n 1 | grep -q 'CPU IS OPERATIONAL')

## 2. Early increments — measurement and pipeline, before any MVP work

- [x] [checks] One small script per ACCEPTANCE.md milestone — checks/z01.sh … checks/z08.sh (z01 the flag, z02 the 8080 untouched, z03 ZEXDOC, z04 ZEXALL, z05 the A> prompt, z06 the 8080 stays an 8080, z07 the headless proof, z08 the done state), each self-contained on checks/lib.sh: fetch its fixtures into gitignored fixtures/ from the REFERENCES.md URLs (ZEXDOC.COM/ZEXALL.COM from the anotherlin/z80emu testfiles URLs, TST8080/8080EXM from altairclone), build the release binary, run the real product command for its milestone, compare against the verdict GOAL.md quotes, write evidence to .git/openloop-evidence/zNN.txt, print zNN: PASS or zNN: FAIL: why (exit 0/1); nothing tests PLAN.md or the loop's own files; the scripts for milestones not yet closed stay red — that is the measurement, not a claim. (check: ls checks/z0*.sh | wc -l | grep -qx 8 && ./checks/z01.sh)

- [x] [devops] CI and release pipeline near the start: .github/workflows/ci.yml runs fmt, clippy, build and test on push and pull request; .github/workflows/release.yml on a v* tag builds the linux x86_64 binary and publishes a GitHub Release with the matching CHANGELOG section as notes; Cargo.toml version and CHANGELOG move to the next minor (0.3.0); the repo builds from a fresh clone with no untracked dependencies. (The CI download of ZEXDOC/ZEXALL and the outcomes 1–5 headless run land with the done-state M14.) (check: test -f .github/workflows/ci.yml && test -f .github/workflows/release.yml && grep -q clippy .github/workflows/ci.yml && grep -q fmt .github/workflows/ci.yml && grep -q test .github/workflows/ci.yml && grep -Eq 'v\*' .github/workflows/release.yml && grep -qi release .github/workflows/release.yml && rm -rf /tmp/opencode/fresh-z80 && git clone -q . /tmp/opencode/fresh-z80 && (cd /tmp/opencode/fresh-z80 && ./verify.sh) && grep -Eq '^version = ' Cargo.toml && test -s CHANGELOG.md)

## 3. MVP — real Z80 programs run in the terminal (ACCEPTANCE M2–M3, reached through the rungs M3–M7)

- [x] M2 The default 8080 is untouched (ACCEPTANCE M2): under the default, `i8080 cpm TST8080.COM` still prints `CPU IS OPERATIONAL`, `8080EXM` still ends every group passing with `Tests complete`, and the assembler, the game and every existing check (verify.sh, checks/) still pass. (check: ./checks/z02.sh)

- [ ] M3 The smallest Z80 program runs — the fewest-instruction ground truth: a hand-written Z80 program of a couple dozen instructions using `EX AF,AF'`, `EXX`, `JR`/`DJNZ`, one `LDIR`, `RLD` and one ED instruction, embedded as machine code in the new i8080-core/tests/z80_mini.rs, loaded at 0100h and run through run_cpm on the Z80 core, prints its exact expected BDOS text; the test is written first and seen red for a real reason, never a compile error. (check: cargo test -p i8080-core --test z80_mini)

- [ ] M4 The CB prefix group executes: every RLC/RRC/RL/RR/SLA/SRA/SLL/SRL/SET/RES/BIT on every register with its flag effects, asserted register-and-flag by register in the new i8080-core/tests/z80_cb.rs. (check: cargo test -p i8080-core --test z80_cb)

- [ ] M5 The ED prefix groups execute: 8-bit (NEG, RETN, RETI, RLD, RRD, LD I/A, LD A/I, …), 16-bit (ADC HL, SBC HL, ADD HL, rr, SBC HL, rr, LD (nn), HL, …) and the block/I-O group (LDI/LDDR/LDD/LDIR, CPI/CPIR/CPD/CPDR, INI/INIR/INDR/IND, OUTI/OTIR/OUTD/OTDR, …) with their flag effects, asserted in the new i8080-core/tests/z80_ed.rs. (check: cargo test -p i8080-core --test z80_ed)

- [ ] M6 IX/IY, relative jumps and the alternate register set execute: DD/FD-prefixed instructions with displacements on IX and IY, JR/JR Z/JR NZ/JR C/JR NC, DJNZ, EXX, EX AF,AF', 16-bit PUSH/POP of IX/IY and LD SP,IX, asserted in the new i8080-core/tests/z80_ixiy.rs. (check: cargo test -p i8080-core --test z80_ixiy)

- [ ] M7 Z80 flag semantics and the undocumented duplicates: flag bit 1 N set by subtraction (and used by DAA after a subtraction as well as an addition), P/V as overflow after arithmetic vs parity after logic, bits 3 and 5 copying result bits (Young's paper), and the opcodes that are 8080 duplicates (08, 10, 18, 20, 28, 30, 38, CB, DD, ED, FD) executing as Z80 instructions — asserted in the new i8080-core/tests/z80_undoc.rs; in 8080 mode nothing changes. (check: cargo test -p i8080-core --test z80_undoc)

- [ ] M8 ZEXDOC passes end to end (ACCEPTANCE M3): `i8080 cpm --cpu z80 ZEXDOC.COM` prints the banner `Z80 instruction exerciser`, then all 67 group-name lines dot-padded ending `  OK`, then `Tests complete`; no line shows `ERROR **** crc expected:`. (check: ./checks/z03.sh)

- [ ] [ux] First real use: a tester, blind to the author's notes (reading only GOAL.md, README.md, --help and program output first), fetches ZEXDOC.COM from its REFERENCES.md URL, runs `i8080 cpm --cpu z80 fixtures/ZEXDOC.COM` in a real terminal like a person — watches the banner, the 67 dot-padded OK lines, `Tests complete`, the host speed with no waiting, and that the default 8080 path still behaves as today — judges the experience a person expects from a CPU exerciser in a terminal and reports; the report is the headed `## ux/reports/z80-quick.md` section inside NOTES.md (the ux write scope cannot create files under ux/). (check: grep -q '^## ux/reports/z80-quick.md' NOTES.md)

## 4. Deepen correctness and completeness (ACCEPTANCE M4–M7, plus the interrupt core)

- [ ] M9 Interrupts as UM0080 describes, proven by unit tests (CP/M raises none; a later machine on this core — a Sega Master System — needs mode 1 and NMI): a maskable interrupt in IM 0/1/2 accepted when enabled (the DI/EI flip-flop, EI deferred one instruction), the non-maskable interrupt to 0066h, and I/R register behavior — new i8080-core/tests/z80_int.rs. (check: cargo test -p i8080-core --test z80_int)

- [ ] M10 ZEXALL passes (ACCEPTANCE M4): `i8080 cpm --cpu z80 ZEXALL.COM` gives the same screen as M8 — all 67 lines `OK`, then `Tests complete` — with ZEXALL checking all eight flag bits (mask FFh). (check: ./checks/z04.sh)

- [ ] M11 From the real CP/M prompt (ACCEPTANCE M5): `i8080 disk put cpm.img ZEXDOC.COM ZEXALL.COM`, `i8080 boot --cpu z80 cpm.img`, then typing `ZEXDOC` (Enter) at `A>` shows the M8 screen and returns to `A>`; same for `ZEXALL`; CP/M itself (8080 code) runs on the Z80 unchanged. (check: ./checks/z05.sh)

- [ ] M12 The 8080 stays an 8080 (ACCEPTANCE M6): `i8080 cpm ZEXDOC.COM` with no `--cpu z80` does NOT end with all 67 `OK` and `Tests complete`. (check: ./checks/z06.sh)

- [ ] M13 Headless proof of M11 (ACCEPTANCE M7): `i8080 boot --cpu z80 --headless --keys keys.txt cpm.img` prints the console output with no terminal — the same ZEXDOC and ZEXALL screens as M11, ending back at `A>`. (check: ./checks/z07.sh)

- [ ] [ux] The A> prompt like a person: a fresh tester, blind to the author's notes, runs `i8080 mkdisk`, `i8080 disk put cpm.img ZEXDOC.COM ZEXALL.COM` and `i8080 boot --cpu z80 cpm.img` in a real terminal over SSH, types `ZEXDOC` and `ZEXALL` at `A>` paced one key at a time the way a person types, sees both exerciser screens and the return to `A>`, warm-boots with Ctrl-C and quits with Ctrl-] leaving the terminal exactly as it was — judges the experience a person expects from CP/M on a terminal and reports; the report is the headed `## ux/reports/z80-prompt.md` section inside NOTES.md. (check: grep -q '^## ux/reports/z80-prompt.md' NOTES.md)

## 5. Polish and exact conformance (ACCEPTANCE M8)

- [ ] M14 Done state: CI on push and pull request runs build, tests, clippy and fmt, downloads ZEXDOC.COM and ZEXALL.COM from their source URLs and runs outcomes 1–5 headless; a `v*` tag builds the linux x86_64 binary and publishes a GitHub Release with the CHANGELOG section as notes; the README gains a Z80 section (`--cpu z80`, and where to download ZEXDOC/ZEXALL — the URLs, not the files); the tag matches the Cargo.toml version, which has moved to the next minor. (check: ./checks/z08.sh)

## 6. Release play (last item, after the last ACCEPTANCE milestone)

- [ ] M15 [ux] Release play: a fresh tester, blind to the author's notes, installs the product the way the README says and uses it like a first-time person — puts ZEXDOC.COM and ZEXALL.COM on a disk with `i8080 disk put`, boots `i8080 boot --cpu z80 cpm.img`, runs both at `A>`, quits with Ctrl-] — and judges whether it is what such a person expects (no check: the play is the check)
