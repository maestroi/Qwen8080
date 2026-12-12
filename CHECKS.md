# CHECKS.md — ground-truth checks (i8080)

Round 1 (2026-12-12): **no ground-truth check passes yet** — the repo is docs-only (no Cargo.toml, no src/, no binary). The evidence script `./verify.sh` exits 1 with `verify: FAIL: no Cargo.toml: Rust workspace not scaffolded yet` — the intended empty-repo gate (TOOLS.md), covered by PLAN's M1. As each check passes, add a bullet here: `- **name** (milestone): `command`` (exit 0 = pass).

## Planned checks — weak spots flagged now (so later sessions judge the check, not just the exit code)

- **M8 headless frame**: `./target/release/i8080 play --headless --frames 30 --screenshot /tmp/m8.png games/invaders.bin && test -s /tmp/m8.png` — weak: proves only a non-empty file; should assert start-screen content against a known-good reference frame.
- **M10 play diff**: `... && ! cmp -s /tmp/m10-start.png /tmp/m10-play.png` — weak: proves the screen changed, not that enemies die or the score changes (PLAN already carries a `fix:` item to strengthen this).
- **M12 rate**: 600 headless frames in 8–13 s wall — a timing range; reasonable as a rate proof, keep.
- **M13 gate**: `grep -q "OK: all checks passed" /tmp/verify.log` — string only; only as strong as the checks inside verify.sh (those compare against the fixtures' verdict strings — good).
- **M14 release**: `gh release view "v$v" --json assets -q '.assets | length' | grep -qx 1` — count only; confirm the asset is the linux x86_64 binary.
- Evidence files must be named `<check>.png / <check>.ref.png / <check>.txt` under `$(git rev-parse --git-dir)/openloop-evidence/` (LESSONS.md); the plan's current /tmp paths must be reconciled with this when the acceptance harness (top PLAN item) lands — no evidence files exist yet, so no rename increment is added now.
