# Notes (older entries: NOTES-archive.md)

## ux/reports/cpu-tests.md

> Deviation, stated plainly (LESSONS.md): this report's deliverable is ux/reports/cpu-tests.md, but the increment's enforced write scope is NOTES.md + PLAN.md only, so the tester can never create that file (two attempts were reverted for touching it). This headed section inside NOTES.md IS the report; it stands alone, and later rungs append their Edges/Judgment subsections below.

### Rung 1 — checks (run first, in order, until all four PASS)

| command | exit code | verdict |
|---|---|---|
| ./checks/m03.sh | 0 | m03: PASS (first run) |
| ./checks/m04.sh | 0 | m04: PASS (first run) |
| ./checks/m05.sh | 0 | m05: PASS (first run) |
| ./checks/m06.sh | 0 | m06: PASS (first run); its evidence ends "test result: ok. 2 passed" — GOAL's exact counts (TST8080 651 instr/4924 cycles, 8080PRE 1061/7817) are asserted there |

### Rung 1 — the first screen a user sees

| command | exit code | output / verdict |
|---|---|---|
| ./target/release/i8080 (no args) | 1 | usage block ending "(commands land in later milestones; see PLAN.md)" — misrepresents the product: cpm is done |
| ./target/release/i8080 --help | 1 | same usage block; --help exiting 1 is against convention |
| ./target/release/i8080 play games/x.bin | 1 | generic usage — play not implemented at this rung (expected; M9+/M10 not met) |
| ./target/release/i8080 asm foo.asm -o foo.bin | 1 | generic usage — asm not implemented at this rung (expected; M7/M8 not met) |

### Rung 1 — the four CP/M test programs (release-built binary, as GOAL.md says a person runs them)

| command | exit code | verdict |
|---|---|---|
| ./target/release/i8080 cpm fixtures/TST8080.COM | 0 | Microcosm banner + " CPU IS OPERATIONAL" — M3 met (0.00s) |
| ./target/release/i8080 cpm fixtures/8080PRE.COM | 0 | "8080 Preliminary tests complete" — M4 met (0.00s) |
| ./target/release/i8080 cpm fixtures/CPUTEST.COM | 0 | banner + ABCDEFGHIJKLMNOPQRSTUVWXYZ + "CPU IS 8080/8085" + BEGIN/END TIMING TEST + "CPU TESTS OK" — M5 met (0.12s; the letters are passed tests per GOAL #3) |
| ./target/release/i8080 cpm fixtures/8080EXM.COM | 0 | 25 "PASS! crc is:<hex>" lines, 0 ERROR lines, ends "Tests complete" — M6 met (11.20s, inside the minutes-not-hours bound) |

fixtures/ copies cmp byte-identical to the .git/openloop-ref reference copies. GOAL #1/#2 exact counts cannot be judged by hand from CLI output (the CLI prints only the program's console); they are met by the m6_counts assertions inside the m06 PASS above.

### Rung 1 — edges this tester hit (ahead of the dedicated Edges rung)

| command | exit code | verdict |
|---|---|---|
| ./target/release/i8080 cpm fixtures/NOSUCH.COM | 1 | one line "i8080: cpm: fixtures/NOSUCH.COM: cannot read: No such file or directory (os error 2)" — met, no panic |
| ./target/release/i8080 cpm fixtures (a directory) | 1 | one line "i8080: cpm: fixtures: cannot read: Is a directory (os error 21)" — met |
| ./target/release/i8080 cpm (no file) | 1 | usage block — acceptable |
| ./target/release/i8080 cpm /tmp/opencode/empty.com | 1 | one line "i8080: cpm: /tmp/opencode/empty.com: file is empty" — met |
| ./target/release/i8080 cpm README.md (non-.COM text) | 0 | NO output at all — silent success on a wrong file: GAP (GOAL promises a one-line error + rc 1 for an invalid file) |

### Rung 1 — milestone verdicts and ranked experience gaps

M3 met, M4 met, M5 met, M6 met — all four pass texts and rc 0 observed personally; checks m03–m06 PASS. M7+ not met (asm/play stubs, no games/ — expected at this rung).

Ranked experience gaps, worst first:
1. The first screen lies: usage/--help claim commands "land in later milestones" while cpm is the shipped, fully-passing product; --help also exits 1.
2. README says "Status: early (M2 done)" and "exits 1 until subcommands land (M3+)", shows no way to run the CPU tests, and never says where the four .COM come from (fixtures/ is gitignored; a fresh clone has no test programs).
3. cpm on a wrong/invalid file exits 0 with total silence.
4. Unimplemented asm/play print the generic usage instead of "not implemented yet".

(Later rungs: append Edges / Judgment subsections here, below this line.)
- [qa] QA-PASS [ux] rework first-rung CPU-test report as headed NOTES.md section — all claims true, goal met by real output. | 1) `./verify.sh` → `verify: OK` rc 0; `./checks/m03/m04/m05.sh` → all `PASS` rc 0; `./checks/m06.sh` → PASS rc 0, evidence m06.txt: 25 `PASS! crc is:` lines (incl. `<daa,cma,stc,cmc> bb3f030c`), 0 ERROR, `Tests complete`, ends `test result: ok. 2 passed`; `cargo test -p i8080-cli --test m6_counts` → 2 passed (GOAL's 651/4924 + 1061/7817 really asserted). | 2) Release binary as a user runs it: TST8080 → ` CPU IS OPERATIONAL` rc 0; 8080PRE → `8080 Preliminary tests complete` rc 0; CPUTEST → A–Z letters + `CPU TESTS OK` rc 0 (0.12s); 8080EXM → 25 PASS/0 ERROR/`Tests complete` rc 0 (12.2s, minutes-not-hours bound); all four fixtures cmp byte-identical to .git/openloop-ref. Edges: missing file/directory/empty → one line each rc 1, no panic; README.md → silent rc 0 (recorded honestly as gap #3); no-args/--help/play/asm → usage rc 1 with the "later milestones" line (recorded as gap #1) — every NOTES.md row reproduced. | 3) Goal met: `grep -q '^## ux/reports/cpu-tests.md' NOTES.md` → rc 0 (line 126); section stands alone with deviation stated plainly, Rung-1 checks/first-screen/four-program/edges tables and an append marker for later Edges/Judgment rungs; `ux/` NOT created (write scope NOTES.md+PLAN.md only, as two prior attempts proved); PLAN.md has the 3 fix items + re-check directly below the increment, 0 duplicates inserted; evidence .git/openloop-evidence/ux-cpu-rework/ = MANIFEST + 17 captures; `git status` clean. | 4) ACCEPTANCE.md: M1–M6 met by real output; M7+ not claimed (asm/play stubs, expected at this rung). No TUI/keys/timing changed; the only user-facing feature, `i8080 cpm <file.com>`, exercised with its real flags on all four programs + edges. | Bookkeeping only (not held against): claimed 8080EXM wall 11.20s vs my measured 12.22s — run-to-run variance, immaterial; CPUTEST 0.12s matches exactly.

## fix: usage and --help tell the truth (session)

- TDD: new `i8080-cli/tests/help_text.rs` (5 tests) written first, saw all 5 FAIL on the old code (`--help` exited 1 with the "later milestones" line; asm/play printed generic usage), then implemented `usage_text()`/`not_implemented()` in main.rs and saw 5 pass. `--help`/`-h` now print usage on stdout exit 0; the "(commands land in later milestones; see PLAN.md)" line is gone; asm/play say `i8080: <cmd> is not implemented yet` exit 1; bare i8080 keeps usage (exit 1) with the cpm line.
- Evidence (real output): `$ ./target/release/i8080 --help | grep -q "run a CP/M program" && ! ./target/release/i8080 --help | grep -q "later milestones" && echo PASS` → `ITEM-CHECK PASS`; `--help` rc=0; `asm foo.asm -o foo.bin` → `i8080: asm is not implemented yet` rc=1; `play games/x.bin` → `i8080: play is not implemented yet` rc=1; `cpm fixtures/TST8080.COM` → `MICROCOSM ASSOCIATES 8080/8085 CPU DIAGNOSTIC ...` rc=0 (unchanged); `./verify.sh` → `verify: OK` rc 0; `cargo test -p i8080-cli --test help_text` → `test result: ok. 5 passed`. CHECKS.md gained the **help-text** bullet (seen failing before the fix).
- No dead ends; ARCHITECTURE.md unchanged (no interface change — CLI-internal behavior only).
- [qa] QA-PASS: fix: usage/--help truth — all claims true, goal met by observed behaviour change. | 1) Item check exactly as written: `./target/release/i8080 --help | grep -q "run a CP/M program" && ! ./target/release/i8080 --help | grep -q "later milestones"` → ITEM-CHECK PASS; `--help` and `-h` rc=0, print usage with the cpm line kept ("run a CP/M program"), no "later milestones" line; bare `i8080` → same usage rc 1. | 2) `./target/release/i8080 asm foo.asm -o foo.bin` → `i8080: asm is not implemented yet` on stderr, rc 1; `play games/x.bin` → `i8080: play is not implemented yet` rc 1 (plain not-implemented, not generic usage); `cpm fixtures/TST8080.COM` unchanged → Microcosm banner + `CPU IS OPERATIONAL` rc 0. | 3) `./verify.sh` → `verify: OK` rc 0; `cargo test -p i8080-cli --test help_text` → 5 passed (tests assert rc/stdout/stderr of each path, run against the real binary); CHECKS.md gained the help-text bullet as claimed; `cargo build --release` a no-op (binary current); git tree clean. | 4) Features touched by this milestone are CLI-only (no TUI/keys/timing): --help/-h, bare invocation, asm, play, cpm — each exercised with real flags above; M1–M6 remain met from prior evidence, M7+ deliberately untouched (stubs now say so honestly). Bookkeeping note (not held against): the TDD "seen red first" history is unverifiable post-hoc; commit 325fd80 contains tests + fix together and CHECKS.md records the red state.

## fix: README tells a first-time user how to run the CPU tests today (session)

- Docs-only increment (no source change, so no TDD test file): replaced the stale "Status: early (M2 done)" block and the Run line "exits 1 until subcommands land (M3+)" with M3–M6 reality; added a "Run the CPU tests" section with the real command `./target/release/i8080 cpm fixtures/TST8080.COM` and the four .COM sources (https://altairclone.com/downloads/cpu_tests/ per LICENSES.md; not committed, fixtures/ is gitignored); added a `fixtures/` line to the repository layout. ARCHITECTURE.md untouched (no interface change).
- Evidence (real output): `grep -q "i8080 cpm" README.md && ! grep -q "M2 done" README.md` → ITEM-CHECK PASS rc 0; `./target/release/i8080 cpm fixtures/TST8080.COM` → ends ` CPU IS OPERATIONAL` rc 0 (README command runs verbatim); `./verify.sh` → `verify: OK` rc 0.
- [qa] QA-PASS: fix: README CPU-tests instructions — all claims true, goal met by real output. | 1) Item check `grep -q "i8080 cpm" README.md && ! grep -q "M2 done" README.md` → PASS rc 0; `git diff c85b5a0..HEAD -- README.md` shows the "Status: early (M2 done)" block and the "exits 1 until subcommands land (M3+)" Run line replaced, and a new "## Run the CPU tests" section with `./target/release/i8080 cpm fixtures/TST8080.COM` + altairclone provenance (URL matches LICENSES.md; `/fixtures/` is .gitignore line 19; checks/m06.sh lines 9/31/33 really fetch that URL); commits are docs-only (README.md+NOTES.md, then MILESTONE-MET), tree clean. | 2) README commands run verbatim as a user: TST8080 → `CPU IS OPERATIONAL` rc 0; 8080PRE → `8080 Preliminary tests complete` rc 0; CPUTEST → A–Z letter run + `CPU IS 8080/8085` + `CPU TESTS OK` rc 0; 8080EXM → 25 `PASS! crc is:` lines, 0 ERROR, ends `Tests complete`, rc 0 in 11.6s; `--help` → usage rc 0; asm/play → `not implemented yet` rc 1 — every README statement true, so "all four pass" claim stands. | 3) `./verify.sh` → `verify: OK` rc 0 (all suites green incl. m2_bdos 3, m3 2+9, m5 27, m6_daa 3, m6_counts 2). | 4) ACCEPTANCE.md: M1–M6 met by this run's real output; M7+ untouched (asm/play stubs) and not claimed by the README. No TUI/keys/timing changed; the milestone's only user-facing surface is the docs, and every command they print was exercised. Bookkeeping only: NOTES.md's earlier 8080EXM timings (11.2/12.2s) vs my 11.6s — run-to-run variance, immaterial.

## fix: a cpm run with no console output prints a one-line note (session)

- TDD: new `i8080-cli/tests/silent_run_note.rs` (3 tests) written first — saw 2 FAIL on the old code ("a no-output run must print a one-line note, not stay silent"; "cpm README.md must not be a silent success"), control test green — then implemented the note in `run_cpm_file` and saw 3 pass. Design per the item: the program ran, so exit stays 0; the note goes on stderr (one line, `i8080: cpm: <path>: ran but produced no console output`) so stdout stays pure program output. First test run was red for a wrong reason (my temp path used `../../README.md` from the crate dir — actually `../README.md`; ENOENT, exit 1); fixed the path, re-saw the real red before implementing.
- Evidence (real output): `./target/release/i8080 cpm README.md` → `i8080: cpm: README.md: ran but produced no console output`, rc 0; item check `./target/release/i8080 cpm README.md 2>&1 | grep -q .` → ITEM-CHECK PASS rc 0; `cpm fixtures/TST8080.COM` → ends ` CPU IS OPERATIONAL` rc 0 (unchanged, no note on a printing program); missing file → one-line error rc 1; directory → rc 1; `cargo test -p i8080-cli --test silent_run_note` → `test result: ok. 3 passed`; `./verify.sh` → `verify: OK` rc 0. CHECKS.md gained the **silent-run-note** bullet (seen red before the fix). ARCHITECTURE.md untouched (CLI-internal behavior, no interface change).
- [qa] QA-PASS: fix silent-cpm-run note — all claims true, goal met by observed behaviour change. | 1) Item check as written: `./target/release/i8080 cpm README.md 2>&1 | grep -q .` → rc 0; real run prints exactly `i8080: cpm: README.md: ran but produced no console output` on stderr, rc 0, stdout 0 bytes (pure). Previously this was silent (NOTES-archive gap #3) — the fix changes real behaviour, and the "no output" premise is real (stdout empty), not a vacuous check. | 2) `./verify.sh` → `verify: OK` rc 0; `silent_run_note` 3 passed (incl. control: printing program gets no note); release binary current (`cargo build --release` no-op), git tree clean. | 3) Printer programs unchanged end-to-end, no note on any: TST8080 → ` CPU IS OPERATIONAL` rc 0 (stderr empty); 8080PRE → `8080 Preliminary tests complete`; CPUTEST → `CPU TESTS OK`; 8080EXM → `Tests complete` rc 0 in 11.7s. Edges unchanged: missing file / directory → one line each rc 1. | 4) ACCEPTANCE.md: M1–M6 met by this run's real output (M7+ untouched, stubs honest — expected). Only user-facing surface is `i8080 cpm <file>`, exercised with real flags above; no TUI/keys/timing changed, no files written by the milestone.
