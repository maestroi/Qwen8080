# Direction

**Focus:** land M3 — `i8080 mkdisk cpm.img` writes a new bootable 256,256-byte 8" IBM 3740 image (2 system tracks with CCP/BDOS/BIOS, the DRI tools as files) and a rerun without `--force` gives a one-line error, exit 1; proof: `./checks/cpm03.sh` printing `cpm03: PASS`.

**Parked:** M4 boot/BIOS and any CP/M-source assembly until M3's mkdisk exists (there is no image to boot); do not rely on the loop's https-only downloader for the cpm.z80.de zips — fetch by curl over http per Rulings when those milestones come; do not refile the old mNN scripts or reopen the m08 naming.

**Watch:** cpm03–cpm09 stay red as the open-milestone measurement until their milestones close — that is not a product failure; each cpmNN gate has one canonical name; the refile ping-pong over `checks/m08` naming is resolved (m08-fixed.sh canonical, count 13) — treat any refile of a closed item's check as a plan artifact, not a product failure.

**Rulings:**
- CHECKS.md's (M1)–(M13) tags name the archived pre-CP/M plan (PLAN-archive.md); those checks now serve the new plan's M1 "old behaviour intact" clause — do not renumber them and do not refile them as new-plan milestones.
- The three cpm.z80.de zips are http-only (site certificate expired; the loop's downloader skips http): when M2/M3/M8 need them, fetch with curl over http and commit the source/tool files per LICENSES.md and GOAL's constraints; do not refile REFERENCES.md as broken.
- 2026-12-13 lead run: M1 check rc 0; M2's runnable part passes — TST8080.ASM assembles to bytes identical to TST8080.COM over the length of its output (1478 bytes; the whole-record padding compare is the checks'/tests' job — m07.sh and m7_cli, both green inside verify.sh). A whole-file cmp is stricter than the named contract, not a product failure; no fix: items filed.
- M1 stays unchecked in PLAN.md only until the loop closes it; the next session closes M1 and works the [checks] measurement item — do not re-plan M1.
- 2026-12-13 lead run #2: M1 closed (commit e82f0d9, loop logged green); all checks runnable today re-run green once each — verify.sh "verify: OK", TST8080 "CPU IS OPERATIONAL", M2 TST8080.ASM compare identical over 1478 bytes — no fix: items filed; the [checks] cpmNN item is the next increment, and M2's DUMP.ASM half stays red until cpm2-plm.zip is fetched per the http ruling.
- 2026-12-13 lead run #3: M2's DUMP half closed via the reworked gate (343 bytes, 275-byte verified prefix vs DUMP.COM, DS zeros — the zip's pair is internally inconsistent beyond byte 275, recorded in the gate's evidence); all checks runnable today re-run green once each — verify.sh "verify: OK", cpm01 "cpm01: PASS", cpm02 "cpm02: PASS" — no PLAN.md changes; M3 (`i8080 mkdisk`, gate `./checks/cpm03.sh`) is the next increment, and cpm03–cpm09 reds are the open-milestone measurement, not regressions.
