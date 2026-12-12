# DIRECTION — i8080 (lead, round 2, 2026-12-12)

**Focus:** M1 — scaffold the cargo workspace (i8080-core / i8080-asm / i8080-cli per ARCHITECTURE.md; no unsafe, no emulator/assembler crates) so `./verify.sh` clears the "no Cargo.toml" gate and `cargo build --release && cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` passes; then immediately M2, the first real end-to-end run on real input: `out=$(./target/release/i8080 cpm fixtures/TST8080.COM) && echo "$out" | grep -q "CPU IS OPERATIONAL"`.

**Parked:** the acceptance harness (`scripts/acceptance.sh`), CI/release pipelines and the whole game track (M8–M12) must not be started before the CPU verdicts (M2–M5) and assembler (M7) prove the wiring — they are meters and pipelines for a program that cannot run yet; pixel-exact conformance and polish stay in Phase 4.

**Watch:** round 2 — no repeating-failure pattern yet (nothing is built; the only red is the intended empty-repo gate, re-confirmed this run). Risks: harness/devops items turning green while the real ROM checks stay red (round 1's watch — the new order keeps them below M2/M7); M8/M10's weak checks (non-empty PNG, any diff) mistaken for "the game works" — flagged in CHECKS.md.

**Rulings:**
- `./verify.sh` exiting 1 with "no Cargo.toml" is the intended empty-repo gate (TOOLS.md), not a defect: M1's line already covers it, so no separate `fix:` item was added for it.
- No new `fix:`/`re-verify:`/`[ux]` items this run: an unchecked `fix:` item (M10 pixel-diff strengthening) already exists; finish existing ones before adding more.
- M8's `test -s /tmp/m8.png` and M10's `! cmp -s` are accepted as weak for now; strengthening lands as `fix:` items only after those milestones close, and is flagged in CHECKS.md meanwhile.
- Evidence naming (`<check>.png / <check>.ref.png / <check>.txt` under `$(git rev-parse --git-dir)/openloop-evidence/`, per LESSONS.md) is required of future checks; no evidence files exist yet, so no rename increment — the acceptance harness must adopt it when written.
- REFERENCES.md is kept as-is (exists, 14 primary sources incl. the per-opcode table and Intel's manual); the four .COM fixtures are deliberately refused as reference downloads (executables) and are fetched by verify.sh into gitignored `fixtures/` instead — that is correct, not a gap.
- Round 2: PLAN.md reordered into dependency order — M1 → M2 → acceptance harness → M3–M7 (+ the CP/M/assembler `[ux]` reviews) → CI/release pipelines → game track M8–M12 → M13/M14 + final `[ux]` review. Why: the harness and CI measure/run checks that need a built binary and passing CPU tests; queueing them ahead of M2 risks the infra-green/ROM-red pattern round 1 flagged. (Supersedes round 1's ruling that the old order held.)
- Round 2: no "wire it up" increment added — nothing is built yet (no Cargo.toml/src), so there are no built-but-unwired components; M1 (scaffold) then M2 (first real-input run) are already the top increments and are the wiring path.
- Round 2: the fixture-integrity check passes (all five fixture sizes and head bytes match ACCEPTANCE.md's known-good values; recorded in CHECKS.md as `fixtures-intact`) — test inputs are intact, so later M2–M7 failures are emulator bugs, not bad test data.
- Round 2: the loop-log probe failures "M8 headless frame / M10 play diff / M13 gate / M14 release" are expected (they need a built binary) and are covered by existing unchecked PLAN items (M8, M10 + its `fix:`, M13, M14); no new increments added for them.
