# Direction

**Focus:** M5 — the ED prefix groups execute: 8-bit (NEG/RETN/RETI/RLD/RRD/LD I,A etc.), 16-bit (ADC/SBC/ADD HL,rr, LD (nn),HL) and the block/I-O group (LDI/LDIR/CPI/CPDR/INI/OTIR…) with their flag effects asserted in the new i8080-core/tests/z80_ed.rs, pinning M3/M4's open gotchas (RLD flags H-only, NEG's N flag, T-cycle placeholders) against ZEXDOC's own masks (.git/openloop-ref/zexdoc.z80); proof: `cargo test -p i8080-core --test z80_ed`.

**Parked:** M6–M15 downstream (IX/IY rungs, flags/undoc, the ZEXDOC/ZEXALL runs, A> prompt, headless, interrupts, done state, release play, all [ux] plays); do not re-run the satisfied gates (z01/z02/z06, the M1 check, z80-mini/z80-cb — `./verify.sh` once-each is the only ground truth per lead run) and do not run z03/z04/z05/z07/z08 until M5–M7 land the core.

**Watch:** healthy pattern this goal — M1→M3→M4 each landed with red-before plus deliberately-wrong-input probes and QA re-verification, verify green at every step; the only red measurements are the open items' own (z03/z04/z05/z07/z08), so there is no root cause to attack — continue the rung ladder at M5.

**Rulings:**
- M3/M4/M5/M7 (and M11/M13) are not runnable before M1 lands the flag and M3–M7 land the core; running them early only reproduces M1's failure — they are not run as reference checks before then.
- CHECKS.md's old (M1)–(M13) tags stay as they are per its header note; the new goal's gates are `checks/z01.sh`…`checks/z08.sh` (created by the [checks] item) plus `./verify.sh`.
- The UM0080 PDF URL returns HTTP 403 to the loop fetcher; keep it as the primary source with no replacement — the fetched zexdoc/zexall sources and binaries cover the exerciser facts (67 groups, masks C7h/FFh, LF-CR lines, 8704 bytes).
- M6's negative holds today: ZEXDOC under the default 8080 prints the banner then garbles and never reaches `Tests complete`; the formal z06.sh assertion lands with the [checks] item.
- The new plan's two [ux] items' `grep -q '^## ux/reports/…' NOTES.md` checks are weak floors (report exists, not that the play passed), noted in CHECKS.md; no strengthening item this run — unchecked [ux] items already exist (at-most-one cap).
- Baseline recorded 2026-12-14 after M2, each run once: verify.sh `verify: OK` rc 0; M1's check verbatim rc 0; `./checks/z02.sh` PASS; `./checks/z06.sh` PASS; tree clean at 22c4fa6 — no check fails, so no fix item was added and PLAN.md is unchanged.
- M3 (z80_mini) and M4 (z80_cb) landed green 2026-12-14 (QA-passed, red-before and wrong-input probes); the red zNN scripts (z03/z04/z05/z07/z08) stay unrun until M5–M7 land the core, and the next session starts at M5 (the ED prefix groups) — the old "starts at M3" directive is spent.
- Baseline 2026-12-14 after M4 (lead run, each check once): `./verify.sh` → `verify: OK` rc 0; no other ground-truth check run (z01/z02/z06 parked satisfied gates; z03/z04/z05/z07/z08 unrun per the rulings above) — no check fails, so no fix item was added and PLAN.md is unchanged; the tree is green at M1/M2/M3/M4/[checks]/[devops].
- M12's check `./checks/z06.sh` already passes while M12 is unchecked: the harness auto-greens items whose check passes when it reaches them ([devops]/M2 precedent in openloop.log); no lead action, do not file a fix for it.
