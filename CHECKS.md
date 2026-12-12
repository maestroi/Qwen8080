# CHECKS.md — ground-truth checks (lead session, 2026-12-12)

One bullet per ground-truth check that passes right now. Exit 0 = pass.

- **verify** (M1): `./verify.sh` — exits 0 today, but ONLY via the bootstrap notice "no Cargo.toml yet — project not scaffolded, nothing to verify (pass)". WEAK: it proves no fmt/clippy/test/build behaviour; it becomes the real build gate only once the cargo workspace exists and the notice is gone (M1).

Weak-check notes for this run:
- `verify.sh` is the only check that can run today and its pass is a bootstrap artifact, not evidence of the goal (ACCEPTANCE.md M1 says the same).
- The milestone checks named in PLAN.md (`./tests/proofs/M1.sh` … `M9.sh`, `harden.sh`, `conformance.sh`, `./fetch-tests.sh`) do not exist yet; the `[checks]` increment builds them and they must FAIL until their milestone closes.
- The three `[ux]` gates are covered by `grep -Eqi "verdict" UX-REPORT-*.md`, which is weak on its own (any file containing "verdict" passes); the report content and the tester's actual commands are the real evidence — keep those reports complete, not just verdict-bearing.

Evidence convention for future checks: write evidence to `$(git rev-parse --git-dir)/openloop-evidence/<check>.png` / `<check>.ref.png` / `<check>.txt` (LESSONS.md), overwrite, never numbered copies.
