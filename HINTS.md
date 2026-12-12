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