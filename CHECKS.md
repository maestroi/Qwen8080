# CHECKS

Ground-truth checks that pass right now. A later regression should flip one of these.

- **verify-gate** (M1): `./verify.sh && echo $?` — exit 0, output ends `verify: OK` then `0`; proves fmt/build/clippy/workspace tests all pass (M1 done, QA-passed; re-run after every increment).
- **core-tests** (M2): `cargo test -p i8080-core` — exit 0; was WEAK at M1 (only 3 skeleton tests, nothing executed). M2 adds the real execution test below, so this now includes it.
- **m2-bdos** (M2): `cargo test -p i8080-core --test m2_bdos` — exit 0; runs hand-assembled 8080 code loaded at 0100h through BDOS `CALL 5` and asserts the exact printed bytes: fn 9 prints TST8080.ASM's `OKCPU` string (`\r\n CPU IS OPERATIONAL`, message bytes from the reference listing), fn 2 prints the char in E, fn 0 halts; opcode bytes verified against TST8080.PRN. Seen failing before implementation (`Cpu::step` unimplemented panic) and with a deliberately wrong expected char (left `[72]` vs right `[88]`).

Weak by design (human judgement, noted not automated): the `[ux]` items close on `test -f ux/reports/<name>.md` (file exists) — the plan's convention makes the blind play itself the real check. M3–M13 close on `./checks/mNN.sh` (not built yet; they will compare against the GOAL.md verdicts, not mere exit codes).
