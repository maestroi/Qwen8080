# CHECKS

Ground-truth checks that pass right now. A later regression should flip one of these.

- **verify-gate** (M1): `./verify.sh && echo $?` — exit 0, output ends `verify: OK` then `0`; proves fmt/build/clippy/workspace tests all pass (M1 done, QA-passed; re-run after every increment).
- **core-tests** (M2): `cargo test -p i8080-core` — exit 0; WEAK right now: only 3 skeleton tests pass (power-on state, reset, empty bus) and no 8080 code executes (`Cpu::step` is `unimplemented!`), so exit 0 proves nothing about M2. M2's item check is therefore strengthened to `cargo test -p i8080-core --test m2_bdos`, which fails today (exit 101, "no test target named m2_bdos") until a test that executes embedded 8080 machine code and asserts the exact printed characters exists.

Weak by design (human judgement, noted not automated): the `[ux]` items close on `test -f ux/reports/<name>.md` (file exists) — the plan's convention makes the blind play itself the real check. M3–M13 close on `./checks/mNN.sh` (not built yet; they will compare against the GOAL.md verdicts, not mere exit codes).
