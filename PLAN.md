# PLAN

Intel 8080 emulator (Rust): CP/M test runner, 8080 assembler, arcade game on a Space Invaders-compatible machine. This plan is a ladder: each `- [ ]` item adds one thing a person can see or run on top of the one before. A session works on one item until its `(check: ...)` passes; that may take several sessions.

Order and conventions:

- Walking skeleton first (M1–M2): the thinnest path through every module in ARCHITECTURE.md — M1 stands up all three crates, M2 pushes a few instructions from embedded bytes out a printed character — so the product runs end to end early; `i8080-asm` and `games/` join the path as their first rungs land (M7, M9). Then the MVP (M3–M11): real CP/M programs run, the assembler works, the game plays in the real terminal. Then deepen correctness and completeness (M12). Polish and exact conformance last (M13).
- The walking skeleton and the MVP are ACCEPTANCE.md's first milestones; there is no work before them. Item labels follow plan order: M1 is the first item a session works on, and M1–M13 are ACCEPTANCE.md's milestones — one item per milestone, in milestone order. `[checks]`, `[devops]` and `[ux]` increments are interleaved where noted.
- Milestones that need a whole subsystem at once (the full instruction set, the assembler, the machine) are too big for one visible slice: they are reached through smaller visible rungs within the item, simplest ground truth first (fewest-instruction programs before exercisers; TST8080.PRN per-line bytes for the assembler; the Space Invaders hardware page for the machine). A milestone is never sliced into separate internal-step items.
- Progress is measured, not claimed: from [checks] on, a milestone closes only when its `checks/mNN.sh` script passes. Scripts run the real product and compare against the verdicts in GOAL.md/ACCEPTANCE.md; nothing tests PLAN.md or the loop's own files. Every increment also passes `./verify.sh`, the local gate.
- Exception to the mNN.sh rule: when a `checks/mNN.sh` script is itself wrong — its expectation contradicts the real product, so it can never pass — the item carries a corrected inline check as an indented continuation line (milestoneCheck takes the last check marker; the item line stays byte-identical). M8 is the first case: `checks/m08.sh` expects the error to name line 2, but the bad token `12G` it writes sits on line 3 and the product correctly reports the real line, so the M8 item checks the one-line-error contract directly instead. M11 is a second case, of the action-list kind: `checks/m11.sh` drives the bare list but sends both Esc and q, and GOAL needs one quit key in the list, so the product correctly quits on Esc and the stray q corrupts the shell's next line (`qstty`, rc 127) before the stty comparison runs — there the fix belongs in the measurement: the M11 session adds the missing Enter after launch (list → Enter → game → Esc → list → q → quit, the item's own flow), every assertion unchanged, and lets the stty before/after comparison decide product-side (DIRECTION Rulings).
- Check parens hold only the bare command — no prose, no backticks, no inner parentheses: the loop extracts the command after the check marker and runs it with `sh -c`, so any prose or `$(...)` breaks extraction (the M1 bug diagnosed in HINTS.md). Prose about what a check proves stays in the item body, and a check is only honest if it fails before the milestone's work exists.
- Small `- [ ] fix: ...` items appear only when a closed milestone's check fails or is weak — one per failing check, placed right after that milestone; none is pre-planned here.
- `[ux]` items follow each group of milestones that has a user-facing product: a human tester runs the real product like a user, blind to the author's notes, judges the experience a person expects from this kind of product (not only the milestones), and reports. Milestones whose only check would be a person (M10/M11) use a headless-proxy check in the item; the `[ux]` play after the group is the real check. The skeleton and early-increment phases have no user-facing product yet, so the first `[ux]` follows M3–M6.

## 1. Walking skeleton (M1–M2) — input → CPU → printed character


## 2. Early increments — measurement and pipeline, before any MVP work


## 3. MVP — real programs run, the game plays (M3–M11)

### 3a. The four CP/M test programs (M3–M6)






### 3b. The assembler (M7–M8)


### 3c. The game (M9–M11)


## 4. Deepen correctness and completeness (M12)


## 5. Polish and exact conformance (M13)


No items beyond these are planned.

- [x] regression [checks-title-hud** (M10/T1): `echo 'sleep 2.0']: check `python3 checks/pty_drive.py /tmp/opencode/ux-title.txt 4 -- ./target/release/i8080 play games/invaders.bin; python3 checks/title_hud.py /tmp/opencode/ux-title.txt` — exit 0, prints `title_hud: PASS: the stable attract title reads 'SPACE INVADERS'`; drives the real release binary's attract screen under a pty and decodes the braille title (game rows 6-12, cols 14-96, bit i = cell i left to right) cell-by-cell against a HARDCODED readable "SPACE INVADERS" reference — external ground truth, not this program's FONT table. Requires the last (stable) titled frame to match exactly and a majority of titled frames to match (the game's DRAWTITLE can straddle a frame-budget boundary, so the first couple of titled frames may catch it mid-draw) (evidence `.git/openloop-evidence/title_hud.txt`). Not a rubber stamp: seen failing on the pre-fix (mirrored) font — `title_hud: FAIL: the stable attract title does not read 'SPACE INVADERS'`, 0/233 titled frames exact, every asymmetric glyph mirrored (E stem right, C opens left, N diagonal reversed, '2' reversed) — and the companion Rust test `cargo test -p i8080-cli --test title_hud` (1 passed; same hardcoded reference through `render_grid`) was red on the pre-fix source (`0 passed; 1 failed`) and green after the FONT bit-order flip. Green after the fix: 231/233 titled frames exact (the 2 non-exact frames are the known mid-draw transition frames).` fails at the DONE claim. Make it pass again without weakening the check. (check: `python3 checks/pty_drive.py /tmp/opencode/ux-title.txt 4 -- ./target/release/i8080 play games/invaders.bin; python3 checks/title_hud.py /tmp/opencode/ux-title.txt` — exit 0, prints `title_hud: PASS: the stable attract title reads 'SPACE INVADERS'`; drives the real release binary's attract screen under a pty and decodes the braille title (game rows 6-12, cols 14-96, bit i = cell i left to right) cell-by-cell against a HARDCODED readable "SPACE INVADERS" reference — external ground truth, not this program's FONT table. Requires the last (stable) titled frame to match exactly and a majority of titled frames to match (the game's DRAWTITLE can straddle a frame-budget boundary, so the first couple of titled frames may catch it mid-draw) (evidence `.git/openloop-evidence/title_hud.txt`). Not a rubber stamp: seen failing on the pre-fix (mirrored) font — `title_hud: FAIL: the stable attract title does not read 'SPACE INVADERS'`, 0/233 titled frames exact, every asymmetric glyph mirrored (E stem right, C opens left, N diagonal reversed, '2' reversed) — and the companion Rust test `cargo test -p i8080-cli --test title_hud` (1 passed; same hardcoded reference through `render_grid`) was red on the pre-fix source (`0 passed; 1 failed`) and green after the FONT bit-order flip. Green after the fix: 231/233 titled frames exact (the 2 non-exact frames are the known mid-draw transition frames).`)
- [x] regression [plan [checks] One small script per ACCEPTANCE.md milestone — `che]: check `ls checks/m*.sh | wc -l | grep -qx 13 && ./checks/m01.sh && ./checks/m02.sh` fails at the DONE claim. Make it pass again without weakening the check. (check: `ls checks/m*.sh | wc -l | grep -qx 13 && ./checks/m01.sh && ./checks/m02.sh`)
- [x] regression [plan [ux] Rework the first-rung CPU-test report as a whole — the ]: check `grep -q '^## ux/reports/cpu-tests.md' NOTES.md` fails at the DONE claim. Make it pass again without weakening the check. (check: `grep -q '^## ux/reports/cpu-tests.md' NOTES.md`)
- [x] regression [plan [ux] Edge play, second rung — rework the whole edges area as]: check `awk '/^## ux\/reports\/cpu-tests\.md/{f=1;next} /^## /{f=0} f' NOTES.md | grep -qi '^### edges'` fails at the DONE claim. Make it pass again without weakening the check. (check: `awk '/^## ux\/reports\/cpu-tests\.md/{f=1;next} /^## /{f=0} f' NOTES.md | grep -qi '^### edges'`)
- [x] regression [plan M8 A bad source line gives a one-line error naming file, lin]: check `sh checks/m08-fixed.sh` fails at the DONE claim. Make it pass again without weakening the check. (check: `sh checks/m08-fixed.sh`)
- [ ] regression [plan [checks] One small script per ACCEPTANCE.md milestone — `che]: check `ls checks/m*.sh | wc -l | grep -qx 13 && ./checks/m01.sh && ./checks/m02.sh` fails at the DONE claim. Make it pass again without weakening the check. (check: `ls checks/m*.sh | wc -l | grep -qx 13 && ./checks/m01.sh && ./checks/m02.sh`)