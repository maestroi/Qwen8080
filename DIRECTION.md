# DIRECTION — i8080 (lead, round 1, 2026-12-12)

**Focus:** the top unfinished increment: `scripts/acceptance.sh`, the per-milestone status meter (check: `./scripts/acceptance.sh status`), then immediately M1 — scaffold the cargo workspace (i8080-core / i8080-asm / i8080-cli, no unsafe, no emulator/assembler crates) so `./verify.sh` clears the "no Cargo.toml" gate and `cargo build --release && cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` passes.

**Parked:** M2–M12 (CPU tests, assembler round-trip, game) and M14 (CI/release polish) must not be started ahead of M1 — nothing runs until the workspace exists; within the game track, M8–M12 wait for the CPU verdicts (M2–M5) and assembler (M7) to prove the wiring first; exact conformance (cycle counts, pixel-exact art) stays in Phase 4.

**Watch:** round 1 — no repeating-failure pattern yet; the only red is the intended empty-repo gate. Next-session risks: (a) harness/devops items turning green while the real ROM checks (M2–M5, verify.sh) stay red — keep the walking skeleton thin and run the real fixtures as soon as M1 lands; (b) M8/M10's weak checks (non-empty PNG, any diff) being mistaken for "the game works" — see CHECKS.md.

**Rulings:**
- `./verify.sh` exiting 1 with "no Cargo.toml" is the intended empty-repo gate (TOOLS.md), not a defect: M1's line already covers it, so no separate `fix:` item was added for it.
- No new `fix:`/`re-verify:`/`[ux]` items this run: an unchecked `fix:` item (M10 pixel-diff strengthening) already exists; finish existing ones before adding more.
- M8's `test -s /tmp/m8.png` and M10's `! cmp -s` are accepted as weak for now; strengthening lands as `fix:` items only after those milestones close, and is flagged in CHECKS.md meanwhile.
- Evidence naming (`<check>.png / <check>.ref.png / <check>.txt` under `$(git rev-parse --git-dir)/openloop-evidence/`, per LESSONS.md) is required of future checks; no evidence files exist yet, so no rename increment — the acceptance harness must adopt it when written.
- REFERENCES.md is kept as-is (exists, 14 primary sources incl. the per-opcode table and Intel's manual); the four .COM fixtures are deliberately refused as reference downloads (executables) and are fetched by verify.sh into gitignored `fixtures/` instead — that is correct, not a gap.
- PLAN.md is left unedited this run: its order (harness meter → M1 → devops → M2–M14) holds dependency order, and every failing/weak-check path is already covered by an existing unchecked item.
