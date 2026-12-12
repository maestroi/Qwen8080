# CHECKS

Ground-truth checks that pass right now. A later regression should flip one of these.

- **verify-gate** (M1): `./verify.sh && echo $?` — exit 0, output ends `verify: OK` then `0`; proves fmt/build/clippy/workspace tests all pass (M1 done, QA-passed; re-run after every increment).
- **core-tests** (M2): `cargo test -p i8080-core` — exit 0; was WEAK at M1 (only 3 skeleton tests, nothing executed). M2 adds the real execution test below, so this now includes it.
- **m2-bdos** (M2): `cargo test -p i8080-core --test m2_bdos` — exit 0; runs hand-assembled 8080 code loaded at 0100h through BDOS `CALL 5` and asserts the exact printed bytes: fn 9 prints TST8080.ASM's `OKCPU` string (`\r\n CPU IS OPERATIONAL`, message bytes from the reference listing), fn 2 prints the char in E, fn 0 halts; opcode bytes verified against TST8080.PRN. Seen failing before implementation (`Cpu::step` unimplemented panic) and with a deliberately wrong expected char (left `[72]` vs right `[88]`).
- **checks-m01** (M1): `./checks/m01.sh` — exit 0, prints `m01: PASS`; runs the real `./verify.sh` and requires rc 0 plus a `verify: OK` line (evidence `.git/openloop-evidence/m01.txt`). Seen failing on a deliberately broken input: a badly formatted fn appended → verify.sh exited 1 → `m01: FAIL`.
- **checks-m02** (M2): `./checks/m02.sh` — exit 0, prints `m02: PASS`; runs `cargo test -p i8080-core --test m2_bdos` and requires rc 0, `test result: ok.` and ≥1 passed test (evidence `.git/openloop-evidence/m02.txt`). Seen failing on a deliberately wrong product: BDOS fn 2 printing E+1 → the exact-char test failed (exit 101) → `m02: FAIL`.

`checks/m03.sh`…`checks/m13.sh` now exist too; they fail until their milestone closes (the measurement — the CLI is still the usage stub, no games/, no workflows). Each fetches its fixtures from the REFERENCES.md URLs into gitignored `fixtures/`, runs the real product command, compares against the GOAL.md/ACCEPTANCE.md verdict, and writes evidence to `.git/openloop-evidence/mNN.txt` (m12 also `m12.png`; screenshots are read back only by the independent stdlib reader `checks/png.py`, never project code).

Weak by design (human judgement, noted not automated): the `[ux]` items close on `test -f ux/reports/<name>.md` (file exists) — the plan's convention makes the blind play itself the real check.
