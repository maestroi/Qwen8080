# Direction

**Focus:** M10 — ZEXALL passes on the Z80 quick runner, so `i8080 cpm --cpu z80 ZEXALL.COM` shows 67 `  OK` + `Tests complete` with no `ERROR **** crc expected:`; proof `./checks/z04.sh`. M8/ZEXDOC is now proven end to end, so the next rung is the all-eight-flag sibling, not more core triage.

**Parked:** M11–M13 and M14 until the M10 rung lands; M9 interrupts (no CP/M outcome, GOAL non-goals — below the ladder); exact conformance/polish and the game. Do not re-run z02/z06 without a regression signal, and do not run z05/z07/z08 yet — their reds are recorded measurements for unchecked milestones, not news.

**Watch:** M8's long trail repeated one pattern: several unit/CRC rungs looked green while the real ZEXDOC gate stayed red; only the fixture-backed end-to-end check closed it. Keep every future rung tied to its own reference program before calling it done, and treat listing comments as subordinate to the fixture binary's CRCs.

**Rulings:**
- CHECKS.md's old (M1)–(M13) tags stay as they are per its header note; the new goal's gates are `checks/z01.sh`…`checks/z08.sh` (created by the [checks] item) plus `./verify.sh`.
- The UM0080 PDF URL returns HTTP 403 to the loop fetcher; keep it as the primary source with no replacement — the fetched zexdoc/zexall sources and binaries cover the exerciser facts (67 groups, masks C7h/FFh, LF-CR lines, 8704 bytes).
- The new plan's two [ux] items' `grep -q '^## ux/reports/…' NOTES.md` checks are weak floors (report exists, not that the play passed), noted in CHECKS.md; no strengthening item this run — unchecked [ux] items already exist (at-most-one cap).
- M12's check `./checks/z06.sh` already passes while M12 is unchecked: the harness auto-greens items whose check passes when it reaches them ([devops]/M2 precedent in openloop.log); no lead action, do not file a fix for it.
- z01's clause 3 (`CPU IS OPERATIONAL` under `--cpu z80`) is a stale M1-era golden, not a product regression: TST8080 branches on parity-after-arithmetic P/V, which GOAL.md L20 says a Z80 must not do, and M7's QA pinned the divergence (`CPU HAS FAILED!    ERROR EXIT=01FB`) in i8080-cli/tests/m1_cpu_flag.rs; the PLAN `fix:` item re-points z01 at GOAL's real requirements (flag in `--help`, one-line error rc 1, default-8080 verdict, z80 reaches the core) and the CHECKS.md note says so — do not revert the core to pass it.
- M9 (interrupts) moved below M10–M13: it serves no GOAL outcome for CP/M (the machine raises none) and must not queue ahead of the MVP ladder's remaining rungs.
- Baseline 2026-12-14 after M8 (lead run, each check once): `./verify.sh` → `verify: OK` rc 0; `./checks/z01.sh` → `z01: PASS`; `./checks/z03.sh` → `z03: PASS`. z02/z06 stay un-re-run per the fresh-evidence ruling; z04/z05/z07/z08 stay unrun as parked measurements. No check fails, so PLAN.md changes nothing and M10 is unblocked.
- M8's alu8i listing-comment dispute stays closed in favor of the fixture binary's 15×2048 model; do not re-open it while z03 passes. No new fix/re-verify/ux item is warranted this run.