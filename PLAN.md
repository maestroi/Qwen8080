# Plan — Z80 CPU for the i8080 emulator (quick runner + CP/M machine)

Plan order: walking skeleton (M1), early increments ([checks], [devops]), MVP — a real
program runs on the Z80 (M2–M8), deepen correctness and completeness (M10–M13, then the
interrupt core M9), polish and exact conformance (M14), release play last (M15). Item labels
follow plan order; M1 is the
first item a session works on. The walking skeleton and the MVP are ACCEPTANCE.md's first
milestones (M1 and M2–M3), not work before them. Each `- [ ]` item is one milestone a
person can see or run, with the one shell command that proves it in `(check: ...)`; a
session works on its item until that check passes and may take several sessions.

## 1. Walking skeleton — the `--cpu` flag lives end to end (ACCEPTANCE M1)


## 2. Early increments — measurement and pipeline, before any MVP work



## 3. MVP — real Z80 programs run in the terminal (ACCEPTANCE M2–M3, reached through the rungs M3–M7)





- [x] M6 IX/IY, relative jumps and the alternate register set execute: DD/FD-prefixed instructions with displacements on IX and IY, JR/JR Z/JR NZ/JR C/JR NC, DJNZ, EXX, EX AF,AF', 16-bit PUSH/POP of IX/IY and LD SP,IX, asserted in the new i8080-core/tests/z80_ixiy.rs. (check: cargo test -p i8080-core --test z80_ixiy)

- [x] M7 Z80 flag semantics and the undocumented duplicates: flag bit 1 N set by subtraction (and used by DAA after a subtraction as well as an addition), P/V as overflow after arithmetic vs parity after logic, bits 3 and 5 copying result bits (Young's paper), and the opcodes that are 8080 duplicates (08, 10, 18, 20, 28, 30, 38, CB, DD, ED, FD) executing as Z80 instructions — asserted in the new i8080-core/tests/z80_undoc.rs; in 8080 mode nothing changes. (check: cargo test -p i8080-core --test z80_undoc)

- [x] fix: z01 — sub-test 3 (`cpm --cpu z80 fixtures/TST8080.COM` last line) fails since 0f8f183 (M7) with `CPU HAS FAILED!    ERROR EXIT=01FB`, want `CPU IS OPERATIONAL`. Ruled (DIRECTION): not a product regression — TST8080 is an 8080 diagnostic that branches on parity-after-arithmetic P/V, which GOAL.md L20 says a Z80 must not do; the golden was recorded at M1 when the Z80 was still the 8080 step loop, and M7's QA pinned the divergence in i8080-cli/tests/m1_cpu_flag.rs. Correct the check's reference comparison to what GOAL.md actually requires: `--help` names `--cpu` with both values, `cpm --cpu ppc` is exactly one line naming both values with rc 1, the default 8080 still ends `CPU IS OPERATIONAL` (GOAL outcome 1), and `--cpu z80` reaches the core and runs TST8080 to its own verdict (not a stub). (check: ./checks/z01.sh)

- [x] regression [ci]: GitHub CI fails on the pushed branch: workflow "CI" failure (https://github.com/maestroi/Qwen8080/actions/runs/49333081586): failed job "fmt, clippy, build, test" step "Run ./verify.sh (fmt check, build, clippy, tests)". The failed steps' log is in .git/openloop-ci-failed.log (if present): read it first. Read the workflow file, then reproduce the failing step locally the way the runner runs it (a fresh clone in a temp dir, no terminal: stdin from /dev/null, `setsid`, no TERM; only the tools the workflow installs) and fix the cause in the code or tests; never weaken or skip the check in the workflow. (check: `/home/openloop/.local/bin/openloop ci`)
- [x] M8 rework the Z80 execution path in `i8080-core` (`src/lib.rs`) as a whole so ZEXDOC passes end to end (ACCEPTANCE M3), applying the fix set NOTES.md's M8 handoff already diagnosed: the six core bugs (DAD ~:1423 clear N + H = carry out of bit 11; DD ADD ix,N ~:1040 clear N; 0x26/0x2E ~:1140 write displacement to IXH/IXL; mod-rm 4/5 ALU ~:1178 IXH/IXL ops; CPI/CPD ~:902 X/Y from result; SUB ~:446 X/Y from operand), the fixture-hardware RLD/RRD swap (ED 67 = RRD op, ED 6F = RLD op, standard flags) and LD8RRX mod-01 reg≠6/rm≠6 using IXH/IXL fields — and the ZEXDOC model's alu8i enumeration fix to 28,672 = 14×2048 cases per `.git/openloop-ref/zexdoc.z80:226`, the item the last attempt left unapplied (its harness still ran 15×2048); recreate the dropped `i8080-core/tests/z80_m8.rs` harness driving the full group chain, and re-pin the remaining `z80_undoc` cases (`daa_uses_n`, `pv_parity_after_logic` RRD case, `f3_f5_copy_result_bits`, NEG 0xBB) to ROM-verified behavior by re-recording against the outside reference (the zexdoc.z80 listing / ROM), never inventing expected values that diverge from it — so `cargo test --release -p i8080-core` is green and `i8080 cpm --cpu z80 ZEXDOC.COM` prints the banner `Z80 instruction exerciser`, all 67 group-name lines dot-padded ending `  OK`, `Tests complete`, and no `ERROR **** crc expected:` line. (check: ./checks/z03.sh)

- [x] [ux] First real use: a tester, blind to the author's notes (reading only GOAL.md, README.md, --help and program output first), fetches ZEXDOC.COM from its REFERENCES.md URL, runs `i8080 cpm --cpu z80 fixtures/ZEXDOC.COM` in a real terminal like a person — watches the banner, the 67 dot-padded OK lines, `Tests complete`, the host speed with no waiting, and that the default 8080 path still behaves as today — judges the experience a person expects from a CPU exerciser in a terminal and reports; the report is the headed `## ux/reports/z80-quick.md` section inside NOTES.md (the ux write scope cannot create files under ux/). (check: grep -q '^## ux/reports/z80-quick.md' NOTES.md)
- [x] fix: the Z80 quick runner shows nothing for ~30s then dumps everything at once — `cpm --cpu z80 fixtures/ZEXDOC.COM` takes 37s (host speed, fine) but `timeout 15` and `timeout 30` runs write 0 bytes and a tmux capture at +10s shows only the command line, so a first-time user cannot tell a working run from a hang and kills it; stream the exerciser console output as it is produced (banner first, each group line as it completes, no full-screen clear). (check: curl -fsSL -o fixtures/ZEXDOC.COM https://raw.githubusercontent.com/anotherlin/z80emu/master/testfiles/zexdoc.com && timeout 20 ./target/release/i8080 cpm --cpu z80 fixtures/ZEXDOC.COM | head -1 | grep -q 'Z80 instruction exerciser')
- [x] [ux] re-check: in a real terminal (tmux), `i8080 cpm --cpu z80 fixtures/ZEXDOC.COM` shows the banner within the first second and the OK lines arriving progressively until `Tests complete`; nothing looks hung, the prompt returns clean.

## 4. Deepen correctness and completeness (ACCEPTANCE M4–M7; the interrupt core M9 follows them — it serves no CP/M outcome, GOAL non-goals)

- [ ] M10 rework the Z80 flag model in `i8080-core/src/lib.rs` as a whole so ZEXALL — the M8 exerciser with every group masking all eight flag bits (FFh) — passes end to end (ACCEPTANCE M4), applying the M10 handoff already recorded in NOTES.md (the diagnosis is on record — no separate investigation increment): recover the dropped attempt-2 work from `.git/openloop-attempt-20261214-190254.662930785.patch` and re-apply its five ruled lib.rs edits (DAD Z80 block x/y = (sum>>8) bits 3/5; ADD IX/IY same from sum; `cb_calc` gains `ix_form`, BIT x/y = operand bits 3/5 with plain-CB r=6 using (hl>>8); CPI/CPD per-pass s = r.wrapping_sub(ac), x = s&8, y = s&2; SCF/CCF x/y = A bits 3/5; LDI/LDD X/Y untouched) — which leaves z80_m10 at 7 pass / 4 fail — then, in this same increment, settle the four groups still unmatched against the FF-masked harness CRCs (adc16, ldi1, ldi2, ldd2) per the handoff's next step: fix probe line 649 (`**m` → `*m`), run the per-case LDI/LDD PAIR battery to resolve the ldi2 Y≡1 vs ldd2 Y=mv31 contradiction, and continue the adc16 X/Y search (per-part SOURCE/XOR pairs or MAME/FUSE literature), fixing the core at the cataloged sites (ED ADC/SBC ~:726/:740, DAD ~:1499, ADD IX/IY ~:1062, BIT ~:328, LDI/LDD ~:885, CPI/CPD ~:921) with the ruled flag semantics (X/Y from the ruled source per group, H kept where ruled); recreate the dropped probe as `i8080-core/tests/z80_m10.rs` driving the FF-masked group chain with the listing's own harness algorithm (restore the MITM upper-half packing fix and the all-groups linear-influence asserts) alongside the fixes — test and fixes land together so no increment ends red — so `cargo test --release -p i8080-core` is green, and re-pin any expected values only against the fixture ROM's own CRCs — so `i8080 cpm --cpu z80 ZEXALL.COM` prints the banner `Z80 instruction exerciser`, all 67 dot-padded `  OK` lines, `Tests complete`, and no `ERROR **** crc expected:` line. (check: ./checks/z04.sh)

- [ ] M11 From the real CP/M prompt (ACCEPTANCE M5): `i8080 disk put cpm.img ZEXDOC.COM ZEXALL.COM`, `i8080 boot --cpu z80 cpm.img`, then typing `ZEXDOC` (Enter) at `A>` shows the M8 screen and returns to `A>`; same for `ZEXALL`; CP/M itself (8080 code) runs on the Z80 unchanged. (check: ./checks/z05.sh)

- [ ] M12 The 8080 stays an 8080 (ACCEPTANCE M6): `i8080 cpm ZEXDOC.COM` with no `--cpu z80` does NOT end with all 67 `OK` and `Tests complete`. (check: ./checks/z06.sh)

- [ ] M13 Headless proof of M11 (ACCEPTANCE M7): `i8080 boot --cpu z80 --headless --keys keys.txt cpm.img` prints the console output with no terminal — the same ZEXDOC and ZEXALL screens as M11, ending back at `A>`. (check: ./checks/z07.sh)

- [ ] [ux] The A> prompt like a person: a fresh tester, blind to the author's notes, runs `i8080 mkdisk`, `i8080 disk put cpm.img ZEXDOC.COM ZEXALL.COM` and `i8080 boot --cpu z80 cpm.img` in a real terminal over SSH, types `ZEXDOC` and `ZEXALL` at `A>` paced one key at a time the way a person types, sees both exerciser screens and the return to `A>`, warm-boots with Ctrl-C and quits with Ctrl-] leaving the terminal exactly as it was — judges the experience a person expects from CP/M on a terminal and reports; the report is the headed `## ux/reports/z80-prompt.md` section inside NOTES.md. (check: grep -q '^## ux/reports/z80-prompt.md' NOTES.md)

- [ ] M9 Interrupts as UM0080 describes, proven by unit tests (CP/M raises none; a later machine on this core — a Sega Master System — needs mode 1 and NMI): a maskable interrupt in IM 0/1/2 accepted when enabled (the DI/EI flip-flop, EI deferred one instruction), the non-maskable interrupt to 0066h, and I/R register behavior — new i8080-core/tests/z80_int.rs. (check: cargo test -p i8080-core --test z80_int)

## 5. Polish and exact conformance (ACCEPTANCE M8)

- [ ] M14 Done state: CI on push and pull request runs build, tests, clippy and fmt, downloads ZEXDOC.COM and ZEXALL.COM from their source URLs and runs outcomes 1–5 headless; a `v*` tag builds the linux x86_64 binary and publishes a GitHub Release with the CHANGELOG section as notes; the README gains a Z80 section (`--cpu z80`, and where to download ZEXDOC/ZEXALL — the URLs, not the files); the tag matches the Cargo.toml version, which has moved to the next minor. (check: ./checks/z08.sh)

## 6. Release play (last item, after the last ACCEPTANCE milestone)

- [ ] M15 [ux] Release play: a fresh tester, blind to the author's notes, installs the product the way the README says and uses it like a first-time person — puts ZEXDOC.COM and ZEXALL.COM on a disk with `i8080 disk put`, boots `i8080 boot --cpu z80 cpm.img`, runs both at `A>`, quits with Ctrl-] — and judges whether it is what such a person expects (no check: the play is the check)
