# Direction

**Focus:** land the nine measurement scripts `checks/cpm01.sh`…`cpm09.sh` (the first unchecked PLAN item) — cpm01.sh proving M1 first, each self-contained: fetch its fixtures from REFERENCES.md URLs into gitignored `fixtures/`, run the real product command, print `cpmNN: PASS/FAIL` with evidence under `.git/openloop-evidence/`; proof: `ls checks/cpm*.sh | wc -l | grep -qx 9 && ./checks/cpm01.sh`.

**Parked:** do not start mkdisk/boot/BIOS or CP/M-source assembly (M2's DUMP.ASM ground truth, M3, M4) before the cpmNN scripts exist — measurement first, so every later increment has a gate; and do not rely on the loop's https-only downloader for the cpm.z80.de zips (the log shows them skipped) — fetch by curl over http per Rulings when those milestones come.

**Watch:** the old phase ended in a refile ping-pong over `checks/m08` naming — treat any refile of a closed item's check as a plan artifact, not a product failure; the new cpmNN scripts must each have one canonical name and never re-encode the old mNN scripts' stale-name traps.

**Rulings:**
- CHECKS.md's (M1)–(M13) tags name the archived pre-CP/M plan (PLAN-archive.md); those checks now serve the new plan's M1 "old behaviour intact" clause — do not renumber them and do not refile them as new-plan milestones.
- The three cpm.z80.de zips are http-only (site certificate expired; the loop's downloader skips http): when M2/M3/M8 need them, fetch with curl over http and commit the source/tool files per LICENSES.md and GOAL's constraints; do not refile REFERENCES.md as broken.
- 2026-12-13 lead run: M1 check rc 0; M2's runnable part passes — TST8080.ASM assembles to bytes identical to TST8080.COM over the length of its output (1478 bytes; the whole-record padding compare is the checks'/tests' job — m07.sh and m7_cli, both green inside verify.sh). A whole-file cmp is stricter than the named contract, not a product failure; no fix: items filed.
- M1 stays unchecked in PLAN.md only until the loop closes it; the next session closes M1 and works the [checks] measurement item — do not re-plan M1.
- 2026-12-13 lead run #2: M1 closed (commit e82f0d9, loop logged green); all checks runnable today re-run green once each — verify.sh "verify: OK", TST8080 "CPU IS OPERATIONAL", M2 TST8080.ASM compare identical over 1478 bytes — no fix: items filed; the [checks] cpmNN item is the next increment, and M2's DUMP.ASM half stays red until cpm2-plm.zip is fetched per the http ruling.
