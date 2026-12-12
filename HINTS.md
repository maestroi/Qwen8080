# HINTS

## M1

- Root cause (in the plan line, not in the repo): PLAN.md's M1 item has
  `(check: `./verify.sh && echo $?` prints "verify: OK" then 0)` — prose inside the
  check parens after the backquoted command. The loop's `milestoneCheck`
  (OpenLoop/milestone.go:17-34) takes the text after the last `(check:` up to the
  matching `)` and trims backticks only at the two ends, so the extracted command is
  `./verify.sh && echo $?` prints "verify: OK" then 0` — the backtick after `$?` is
  never closed, and dash fails before running anything:
  `sh: 1: Syntax error: EOF in backquote substitution` (rc 2; reproduced by feeding the
  real extracted string to `sh -c`).
- The repo itself is green and needs no change: `./verify.sh && echo $?` prints
  `verify: OK` then `0` (re-run 2026-12-12: fmt/build/clippy clean, 6 tests pass).
- Exact fix (planner only): rewrite the check parens so they hold only the command,
  e.g. `(check: ./verify.sh && echo $?)` or ``(check: `./verify.sh && echo $?`)`` with
  nothing else inside the parens. Note every other check line in PLAN.md (M2-M13) has
  the same latent problem — prose, quotes or an arrow after the backquoted command —
  and will fail the loop's check run the same way when reached.
- Verify the fix: after the rewrite, the loop's extracted check must be exactly
  `./verify.sh && echo $?`; running it prints `verify: OK` then `0`, rc 0.
- Dead ends: do not edit verify.sh (forbidden, and already green); an increment
  session's edit of the PLAN.md line is reverted by restorePlan
  (OpenLoop/main.go:243-246); a notes/plan-only session commit is reset
  (OpenLoop/main.go:265-266); M2 work is not the blocker for M1.
- Confirmed again in session 3 (re-read of the OpenLoop source + fresh repro):
  the replica of milestoneCheck on the current M1 line extracts exactly
  `./verify.sh && echo $?` prints "verify: OK" then 0` (the backtick after
  `$?` stays open; Trim removes backticks only at the two ends), and `sh -c`
  on it exits 2 with "EOF in backquote substitution". The repo check itself
  passes: `./verify.sh && echo $?` -> `verify: OK` then `0`.
- Which session edits survive: PLAN.md edits are reverted (restorePlan);
  HINTS.md/NOTES.md commits are KEPT — hasCodeChange (review.go:168) counts
  everything except PLAN.md/NOTES.md as a code change (that is why the
  HINTS/NOTES commit f7db940 survived), and tdd() is vacuous for non-src
  changes (tdd.go). This file is therefore the channel that reaches the
  planner.
- Planner path (only roles allowed to rewrite the line): the loop escalates
  via maxContinues=8 (milestone.go:93) -> failItem -> decide() (review.go:35:
  retry up the ladder, then doSplit); M1 is splittable (id has no dot/dash),
  so a split one-shot or a lead run applies the fix above. The split prompt
  reads the last 60 lines of NOTES.md for why; the diagnosis is there.
- Exact replacement for the M1 check parens (command only, nothing else
  inside): `(check: ./verify.sh && echo $?)`. When the planner touches this
  item, normalize every other item's check parens (M2-M13) the same way —
  they all carry prose/quotes/arrows after the backquoted command and will
  fail the loop's check run identically when reached. Measured this session:
  of the 20 `- [ ]` items with a `(check: ...)`, 14 extracted commands fail
  `sh -n` (M1, M2, [checks], [devops], M3, M4, M5, M7, M8, M9, M10, M11,
  M12, M13); the 6 that parse do so only by luck and still run prose as
  commands — normalize all 20.