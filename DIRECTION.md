# DIRECTION

**Focus:** close M1 (its check is already green from this run), land the seven `checks/sw01–sw07.sh` gates and the CI/release workflows, then wire the MVP: embed the unmodified BBCBASIC.COM so `i8080 basic --headless` prints the sign-on — proof: the M2a check in PLAN.md (`grep -q 'BBC BASIC (Z80) Version 5.00'` on a headless BYE run).
**Parked:** M5 HI-TECH C (needs the M4 hard disk first), M7 done-state/release prep/M8 play (after the MVP), exact conformance and polish; do not refile the earlier goals' z01–z08/cpm gates (they wait for the DONE gate per CHECKS.md's 2026-12-13 note); no new fix:/[ux] items while unchecked [ux] items exist.
**Watch:** the previous goal's tty burst-park bug was headless-perfect but froze the real terminal on burst keys — every new `basic`/tty path gets a real-terminal play, not just headless; the DONE gate now runs ~84 earlier-goal checks (~22 min), so keep the new swNN checks headless and fast; warm-boot silence was logged twice as minor — do not let it become churn.

**Rulings:**
- (carried, still holds) Do not revert the Z80 core to pass the old TST8080-under-`--cpu z80` golden: `CPU HAS FAILED` there is correct Z80 flag semantics (GOAL L20 — parity after logic, overflow after arithmetic); that golden is retired in CHECKS.md superseded by z01, and holds only while z01 passes.
- (carried, still holds) Fresh-evidence rule: a diff that touches no surface a milestone rides on lets that milestone's prior real-output QA stand; re-run only the gates the diff can regress — this keeps the 22-minute DONE gate from re-running everything after docs-only changes.
- (2026-12-15) First lead run of this goal: `./verify.sh` → `verify: OK` and `./checks/cpm01.sh`…`cpm09.sh` all PASS, each run exactly once — old behaviour intact, no failing check, no wiring gap, so PLAN.md is unchanged this run and M1's check stands already green.
- (2026-12-15) CHECKS.md's (M1)–(M13) tags name archived pre-CP/M milestones and stay as they are; the new plan's gates are `checks/sw01–sw07.sh`, red until their milestones close — that redness is the measurement, not a claim.
- (2026-12-15) No timing-fix item filed: the slowest checks (z07 3m full ZEXALL, devops fresh-clone ~1m, cpm09 1m) each cost exactly what they prove; none is disproportionate.
