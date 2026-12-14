# Direction

**Focus:** M7 — Z80 flag semantics and the undocumented duplicates: N (flag bit 1) set by subtraction and used by DAA after a subtraction as well as an addition, P/V as overflow after arithmetic vs parity after logic, bits 3 and 5 copying result bits (Young's paper), and the 8080-duplicate opcodes (08/10/18/20/28/30/38/CB/DD/ED/FD) executing as Z80 instructions, 8080 mode unchanged — asserted in the new i8080-core/tests/z80_undoc.rs; proof: `cargo test -p i8080-core --test z80_undoc`.

**Parked:** everything downstream of M7 — M8 ZEXDOC (z03), the [ux] quick play, M9 interrupts, M10 ZEXALL (z04), M11 A> prompt (z05), M12 (z06, auto-greens), M13 headless (z07), the [ux] prompt play, M14 done state (z08), M15 release play; do not re-run the satisfied gates (z01/z02/z06, the M1 check, z80-mini/cb/ed/ixiy — `./verify.sh` once-each is the only ground truth per lead run) and do not run z03/z04/z05/z07/z08 until M7 lands (M5/M6 have).

**Watch:** healthy pattern — M5 and M6 both landed green with red-before plus wrong-input probes and QA re-verification, verify green at every step; the only red measurements are the open items' own, so there is no root cause to attack — continue the rung ladder at M7. Keep in mind: T-cycles are still placeholders (NOTES M5/M6); if M8's ZEXDOC run fails, attack the cycle model and the M7 flag bits before anything else.

**Rulings:**
- M3/M4/M5/M7 (and M11/M13) are not runnable before M1 lands the flag and M3–M7 land the core; running them early only reproduces M1's failure — they are not run as reference checks before then.
- CHECKS.md's old (M1)–(M13) tags stay as they are per its header note; the new goal's gates are `checks/z01.sh`…`checks/z08.sh` (created by the [checks] item) plus `./verify.sh`.
- The UM0080 PDF URL returns HTTP 403 to the loop fetcher; keep it as the primary source with no replacement — the fetched zexdoc/zexall sources and binaries cover the exerciser facts (67 groups, masks C7h/FFh, LF-CR lines, 8704 bytes).
- M6's negative holds today: ZEXDOC under the default 8080 prints the banner then garbles and never reaches `Tests complete`; the formal z06.sh assertion lands with the [checks] item.
- The new plan's two [ux] items' `grep -q '^## ux/reports/…' NOTES.md` checks are weak floors (report exists, not that the play passed), noted in CHECKS.md; no strengthening item this run — unchecked [ux] items already exist (at-most-one cap).
- M12's check `./checks/z06.sh` already passes while M12 is unchecked: the harness auto-greens items whose check passes when it reaches them ([devops]/M2 precedent in openloop.log); no lead action, do not file a fix for it.
- Baseline 2026-12-14 after M6 (lead run, each check once): `./verify.sh` → `verify: OK` rc 0; no other ground-truth check run (z01/z02/z06 parked satisfied gates; z03/z04/z05/z07/z08 unrun — M7 has not landed) — no check fails, so PLAN.md is unchanged; tree clean at 47f4482, green through M1–M6; the next session starts at M7 (z80_undoc), then M8 (z03) — the "starts at M5" directive is spent.
