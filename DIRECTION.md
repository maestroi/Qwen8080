# DIRECTION.md

**Focus:** The top unchecked item — the walking skeleton: a cargo workspace (`i8080-core`, `i8080-asm`, `i8080-cli`) whose thinnest path runs end to end: `i8080 asm games/skeleton.asm -o /tmp/skel.bin && i8080 cpm /tmp/skel.bin | grep -q SKELETON-OK && i8080 play --headless --frames 1 --screenshot /tmp/skel-frame.png games/skeleton.bin && file /tmp/skel-frame.png | grep -q "PNG image data"`. Nothing else starts until that command passes for real.

**Parked:** M3–M5 CPU-test deepening, the game's art/feel, and all Phase-4 polish/conformance — none can run before the skeleton and CLI exist. Also parked: putting the four test `.COM` programs anywhere in the repo — they are CI/fetch-tests.sh-downloaded inputs under a gitignored `refs/` (LICENSES.md); the loop's reference fetcher refuses executables by design and that is correct, not a bug to fix.

**Watch:** First real session after bootstrap — no failure pattern yet. Next run: confirm the skeleton check actually goes red for a real reason before it goes green (LESSONS.md: a test that passes before implementation is not a red test), and that evidence lands in `$(git rev-parse --git-dir)/openloop-evidence/` with `<check>.<ext>` names, not ad-hoc /tmp paths left behind.

**Rulings:**
- The top unchecked PLAN item (skeleton) already IS the wire-up increment — it names the exact files (workspace crates, `games/skeleton.asm`) and the exact end-to-end command — so no separate wiring item was inserted; duplicating it would violate the one-milestone-per-item rule. (2026-12-12)
- `verify.sh`'s bootstrap "no Cargo.toml yet … (pass)" exit 0 is recorded in CHECKS.md as a weak, non-evidential pass; it is not treated as M1 closing. (2026-12-12)
- No fix:/re-verify: items were added this run: no check exists that can fail yet (proof scripts and test inputs are absent by design until the `[checks]` and skeleton increments build/fetch them), and no `- [x]`/`- [!]` lines exist to contradict. (2026-12-12)
- Test programs are test inputs downloaded by `fetch-tests.sh`/CI into gitignored `refs/`, never committed and never treated as loop "references" (the fetcher's refusal of .COM files is expected behaviour). (2026-12-12)
