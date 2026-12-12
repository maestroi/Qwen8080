# DIRECTION

**Focus:** M2 — make i8080-core actually execute 8080 machine code: implement `Cpu::step` (the instructions a small BDOS-print program needs) and add `i8080-core/tests/m2_bdos.rs` that loads embedded code at 0100h, runs it via BDOS CALL 5 (fn 2/9) and asserts the exact printed characters, seen red for a real reason first. Proves: `cargo test -p i8080-core --test m2_bdos` → exit 0 (fails today: exit 101, no such test target).

**Parked:** the Space Invaders machine / game / TUI (M9–M12) — no product to play yet; the assembler (M7–M8) — after the CPU runs real programs; exact conformance and CI/release polish (M13) — last.

**Watch:** M1 burned ~6 sessions on plan-format check parens, not repo work — every check paren now holds a bare command; never let prose back into them. A check that passes before the work exists (M2's old `cargo test -p i8080-core`) lets the loop auto-close an item with no session — every check added must be seen to fail first.

**Rulings:**
- M2's check strengthened from `cargo test -p i8080-core` (passes on 3 skeleton tests alone; the loop would auto-close M2 with no session) to `cargo test -p i8080-core --test m2_bdos` (exit 101 today), with the test file named in the item so the session's contract is explicit. This is the weak-check strengthening applied in place — M2 is unchecked, so a separate increment would duplicate it.
- No separate "wire up" increment inserted: M2 (core executes bytes → printed char) then M3 (CLI `cpm` + TST8080.COM) are already the wiring ladder in dependency order, matching ACCEPTANCE.md's milestone order; the CLI stub is by design until M3.
- Every check paren in PLAN.md now holds only the bare command, per HINTS.md M1's diagnosis (the loop's milestoneCheck leaves an open backtick when prose follows the command; 14 of 20 old checks failed `sh -n`; all 20 extract clean now, verified with a replica + `sh -n`). Item bodies keep the prose; a new header convention bullet forbids prose in check parens.
- Evidence naming folded into the [checks] item (evidence at `$(git rev-parse --git-dir)/openloop-evidence/mNN.txt` / `mNN.png` / `mNN.ref.png`, per LESSONS.md) instead of a separate rename increment — no check output exists yet to rename, and MILESTONE-MET is a lead record, not check output.
- `[ux]` items keep file-existence checks (`test -f ux/reports/<name>.md`): the judgement is inherently human and the plan's convention makes the blind play the real check; recorded as weak in CHECKS.md rather than faked with an automation increment.
- M1 stays `- [x]`: its check re-ran green this session (`verify: OK` / 0) and QA passed it — no re-verify needed. No `- [!]` items exist; no golden screenshots exist yet, so no ratchet increment is due.
