# Direction

**Focus:** M3 — the smallest Z80 program runs: `i8080-core/tests/z80_mini.rs` (written first, seen red for a real reason) loads a hand-written Z80 program using `EX AF,AF'`, `EXX`, `JR`/`DJNZ`, one `LDIR`, `RLD` and one ED instruction at 0100h through `run_cpm` on the Z80 core and asserts its exact expected BDOS text; proof: `cargo test -p i8080-core --test z80_mini`.

**Parked:** M4–M15 and everything downstream (CB/ED/IX-IY/undoc rungs, ZEXDOC/ZEXALL runs, A> prompt, headless, interrupts, done state, release play, both [ux] plays); do not re-run the satisfied gates (z01/z02/z06, the M1 check, verify.sh beyond the once-each ground truth) and do not run z03/z04/z05/z07/z08 until M3–M7 land the core.

**Watch:** the old goal burned 4+ sessions re-running satisfied gates; today's tree is green at M1/M2/[checks]/[devops] and all four ground-truth checks passed once each (verify OK, M1 verbatim rc 0, z02 PASS, z06 PASS), so the only red checks are the open items' own measurements — the whole project now hinges on building Z80 execution, starting at M3.

**Rulings:**
- M3/M4/M5/M7 (and M11/M13) are not runnable before M1 lands the flag and M3–M7 land the core; running them early only reproduces M1's failure — they are not run as reference checks before then.
- CHECKS.md's old (M1)–(M13) tags stay as they are per its header note; the new goal's gates are `checks/z01.sh`…`checks/z08.sh` (created by the [checks] item) plus `./verify.sh`.
- The UM0080 PDF URL returns HTTP 403 to the loop fetcher; keep it as the primary source with no replacement — the fetched zexdoc/zexall sources and binaries cover the exerciser facts (67 groups, masks C7h/FFh, LF-CR lines, 8704 bytes).
- M6's negative holds today: ZEXDOC under the default 8080 prints the banner then garbles and never reaches `Tests complete`; the formal z06.sh assertion lands with the [checks] item.
- The new plan's two [ux] items' `grep -q '^## ux/reports/…' NOTES.md` checks are weak floors (report exists, not that the play passed), noted in CHECKS.md; no strengthening item this run — unchecked [ux] items already exist (at-most-one cap).
- Baseline recorded 2026-12-14 after M2, each run once: verify.sh `verify: OK` rc 0; M1's check verbatim rc 0; `./checks/z02.sh` PASS; `./checks/z06.sh` PASS; tree clean at 22c4fa6 — no check fails, so no fix item was added and PLAN.md is unchanged.
- The red zNN scripts (z03/z04/z05/z07/z08) are measurements of unclosed milestones and stay unrun per the ruling above until M3–M7 land; the next session starts at M3, the first Z80-execution rung.
