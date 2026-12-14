# Direction

**Focus:** the [checks] item — create `checks/z01.sh`…`z08.sh`, one per ACCEPTANCE milestone, each self-contained on checks/lib.sh (fetch fixtures from the REFERENCES.md URLs, run the real product command, compare against the verdict GOAL.md quotes, write `.git/openloop-evidence/zNN.txt`, print `zNN: PASS`/`zNN: FAIL`); proof: `ls checks/z0*.sh | wc -l | grep -qx 8 && ./checks/z01.sh`.

**Parked:** Z80 execution (M3–M7) and everything downstream of it — ZEXDOC (M8), ZEXALL (M10), the A> prompt (M11), headless (M13), interrupts (M9), done state (M14), release play (M15); also do not re-run the old goal's gates (cpm01–cpm09, tryit, openloop gate).

**Watch:** the old goal burned 4+ sessions re-running satisfied gates; today's tree is green at M1 (verify OK, M1 check verbatim rc 0, both 8080 defaults, M6 negative holds), so the only red checks are the open items' own. Work [checks] forward, run each zNN once, and keep ZEXDOC under `--cpu z80` unrun until M3–M7 land the core.

**Rulings:**
- M3/M4/M5/M7 (and M11/M13) are not runnable before M1 lands the flag and M3–M7 land the core; running them early only reproduces M1's failure — they are not run as reference checks before then.
- CHECKS.md's old (M1)–(M13) tags stay as they are per its header note; the new goal's gates are `checks/z01.sh`…`checks/z08.sh` (created by the [checks] item) plus `./verify.sh`.
- The UM0080 PDF URL returns HTTP 403 to the loop fetcher; keep it as the primary source with no replacement — the fetched zexdoc/zexall sources and binaries cover the exerciser facts (67 groups, masks C7h/FFh, LF-CR lines, 8704 bytes).
- M6's negative holds today: ZEXDOC under the default 8080 prints the banner then garbles and never reaches `Tests complete`; the formal z06.sh assertion lands with the [checks] item.
- Baseline recorded 2026-12-14, each run once: verify.sh `verify: OK` rc 0; TST8080 `CPU IS OPERATIONAL` rc 0; 8080EXM `Tests complete` rc 0; tree clean at the bootstrap commits (no source change since the previous goal's DONE).
- M1 is closed and QA-passed (committed; log 12:25 green): its spent ruling ("the next session starts at M1") is dropped — the next session starts at [checks].
- This run re-ran the ground truth once each (verify OK, M1 check verbatim rc 0, both 8080 defaults green, M6 negative holds: banner + garble, 0 `Tests complete`, 0 `  OK` lines); no check fails, so no fix item was added and PLAN.md is unchanged.
- The new plan's two [ux] items' `grep -q '^## ux/reports/…' NOTES.md` checks are weak floors (report exists, not that the play passed), noted in CHECKS.md; no strengthening item this run — unchecked [ux] items already exist (at-most-one cap).
