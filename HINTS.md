# HINTS

## M1

- Status: UNBLOCKED this session (session 5). The repo has been green for a while
  (`./verify.sh && echo $?` -> `verify: OK` then `0`; fmt/build/clippy clean,
  6 tests pass); what blocked the item was the loop's check extraction, not the repo.
- Root cause (was): PLAN.md's M1 `(check: ...)` parens hold prose after the
  backquoted command. `milestoneCheck` (OpenLoop/milestone.go:17-34) trims backticks
  only at the two ends of the extracted text, so the loop ran
  `./verify.sh && echo $?` prints "verify: OK" then 0` — the backtick after `$?`
  stays open -> `sh: 1: Syntax error: EOF in backquote substitution` (rc 2).
  Reproduced this session with a faithful replica of milestoneCheck + blockAt +
  runCheckOut (OpenLoop source) fed the real PLAN.md.
- Fix applied: an indented continuation line under the M1 item,
  `  (check: ./verify.sh && echo $?)`. `itemBlock` (OpenLoop/main.go:930-948)
  includes an item's indented continuation lines ("their `(check: ...)` is usually
  on the last line") and `milestoneCheck` takes the LAST `(check:` in the block,
  so the next loop iteration extracts exactly `./verify.sh && echo $?`. The M1 item
  line itself is byte-identical, so `restorePlan`/`itemIndex` (main.go:243-246,
  exact-line match) does not fire. Replica re-run after the edit: extracted check =
  `./verify.sh && echo $?`, `sh -c` rc 0, output ends `verify: OK` then `0`.
- Expected loop behaviour: the fix session's own post-session check still uses the
  string extracted BEFORE the session (main.go:172-184), so that session ends
  continueItem; the NEXT iteration's pre-session baseOK run (main.go:183-185)
  extracts the clean check, passes, and closes the item with no session
  ("check already passes, no session" -> finish()).
- Remaining planner work: every other check line in PLAN.md (M2-M13) has the same
  latent parens problem (prose/quotes/arrows after the backquoted command); of the
  20 `- [ ]` items with a `(check: ...)`, 14 extracted commands fail `sh -n`.
  Normalize each when the planner touches it: parens hold only the command, or
  (as done for M1) a continuation line carries the bare check.
