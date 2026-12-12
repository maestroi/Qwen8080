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

- [x] fix: the full-screen game list's only help line is navigation ("↑/↓ choose   Enter play   Esc or q quit") while closed M10 promises the list carries "one line on how to play" — a first-time user who never enters the game is not told C coin / 1 start / ←→ or A/D move / Space fire until they play or read --help; extend the list's help line (or add one under the title) to name the game keys, matching the in-game status line (check: echo 'sleep 1' | python3 checks/pty_drive.py /tmp/opencode/ux-fix-list.txt 2 -- ./target/release/i8080 && grep -Eiq 'coin' /tmp/opencode/ux-fix-list.txt && grep -Eiq 'fire' /tmp/opencode/ux-fix-list.txt)
  (check: printf 'sleep 1\nsend q\n' | python3 checks/pty_drive.py /tmp/opencode/ux-fix-list.txt 2 -- ./target/release/i8080 && grep -Eiq 'coin' /tmp/opencode/ux-fix-list.txt && grep -Eiq 'fire' /tmp/opencode/ux-fix-list.txt)
- [x] fix: pressing C (coin) changes nothing on screen and the headless chain never isolates it (m12 p1 carries coin@30+start@60 together, so a coin no-op would still pass d01>0) — show the coin taking effect (e.g. a credit count drawn on the attract screen after a coin) and add a coin-only headless phase to checks/m12.sh whose screenshot differs from the no-key attract frame, proving the coin link the milestone claims (check: echo '30 coin press' > /tmp/opencode/k-coin.txt && ./target/release/i8080 play --headless --frames 45 --screenshot /tmp/opencode/c1.png --keys /tmp/opencode/k-coin.txt games/invaders.bin && ./target/release/i8080 play --headless --frames 45 --screenshot /tmp/opencode/c0.png games/invaders.bin && python3 checks/png.py diff /tmp/opencode/c1.png /tmp/opencode/c0.png | grep -qv '^0$')
- [x] [ux] re-check: after these fixes a first-time user learns the game keys from the list line, sees the coin take effect (credit visible after C; coin-only headless frame differs from no-key), and the game still plays end to end with a clean quit and status line (check: printf 'sleep 1\nsend q\n' | python3 checks/pty_drive.py /tmp/opencode/ux-rc-list.txt 2 -- ./target/release/i8080 && grep -Eiq 'coin' /tmp/opencode/ux-rc-list.txt && echo '30 coin press' > /tmp/opencode/k2.txt && ./target/release/i8080 play --headless --frames 45 --screenshot /tmp/opencode/rc-c1.png --keys /tmp/opencode/k2.txt games/invaders.bin && ./target/release/i8080 play --headless --frames 45 --screenshot /tmp/opencode/rc-c0.png games/invaders.bin && python3 checks/png.py diff /tmp/opencode/rc-c1.png /tmp/opencode/rc-c0.png | grep -qv '^0$' && printf 'sleep 2\nsend \\x1b\nsleep 1\nsend q\n' | python3 checks/pty_drive.py /tmp/opencode/ux-rc-play.txt 6 -- ./target/release/i8080 play games/invaders.bin && grep -q 'C coin' /tmp/opencode/ux-rc-play.txt)

## 5. Polish and exact conformance (M13)

- [x] M13 Done state, exactly: CI on push/PR runs build, tests, clippy and fmt, and downloads and runs all four test programs; the release workflow on v* tags publishes the linux x86_64 binary to GitHub Releases with the CHANGELOG section as notes; README covers install (Releases download or `cargo install --path i8080-cli`), how to run the CPU tests, how to assemble, how to play, and the key map; the tag matches the Cargo.toml version (check: ./checks/m13.sh)
- [x] [ux] Tester takes the published product like a first-time user, following only the README: installs (Releases download or `cargo install --path i8080-cli`), runs `i8080 cpm` on all four test programs, assembles TST8080.ASM and a bad file, plays the game in the terminal, quits cleanly; judges the whole experience a person expects — install, docs, keys, speed, terminal restored — and reports — the report is the headed `## ux/reports/release.md` section inside NOTES.md (the ux write scope cannot create files under ux/); run only after `./checks/m13.sh` PASS (check: grep -q '^## ux/reports/release\.md' NOTES.md)
- [ ] fix: the real-time game loop runs far too fast — in tmux the game returned to its start screen ~3 s after C+1 with no keys sent, and in a second session the ship was gone by ~8 s of firing, while the headless chain shows a 1500-frame (~25 s) game: throttle the interactive loop to the machine's ~60 fps so a person can actually play (check: tmux kill-session -t sp 2>/dev/null; tmux new-session -d -s sp -x 114 -y 66 './target/release/i8080 play games/invaders.bin'; sleep 1; tmux send-keys -t sp c; sleep 0.3; tmux send-keys -t sp 1; sleep 6; tmux capture-pane -p -t sp > /tmp/opencode/ux-speed.txt; tmux kill-session -t sp; ! grep -qi 'PRESS 1' /tmp/opencode/ux-speed.txt)
- [ ] fix: at a 100x40 terminal no score or credit digits are visible anywhere on the game screen, so a person cannot tell whether hits land: draw the score (and credits) inside the visible area, e.g. in the status line (check: tmux kill-session -t sc 2>/dev/null; tmux new-session -d -s sc -x 100 -y 40 './target/release/i8080 play games/invaders.bin'; sleep 1; tmux send-keys -t sc c; sleep 0.3; tmux send-keys -t sc 1; sleep 2; tmux capture-pane -p -t sc > /tmp/opencode/ux-score.txt; tmux kill-session -t sc; grep -Eq '[0-9]{3}' /tmp/opencode/ux-score.txt)
- [ ] fix: Enter pressed ~1 s after launch is ignored on the game list (the list stays up for 3+ s; a later retry works), so a first-time user's first keypress does nothing: make the list interactive as soon as it is drawn (check: tmux kill-session -t en 2>/dev/null; tmux new-session -d -s en -x 114 -y 66 './target/release/i8080'; sleep 1; tmux send-keys -t en Enter; sleep 1; tmux capture-pane -p -t en > /tmp/opencode/ux-enter.txt; tmux kill-session -t en; ! grep -q 'game list' /tmp/opencode/ux-enter.txt)
- [ ] [ux] re-check: after these fixes a first-time user at 100x40 and 114x66 sees the game still running past 6 s, score digits on screen, one Enter from launch starting the game, and the end-to-end play with clean quit and status line still works (check: printf 'sleep 1\nsend \\x1b\nsleep 1\nsend q\n' | python3 checks/pty_drive.py /tmp/opencode/ux-rc-play.txt 6 -- ./target/release/i8080 play games/invaders.bin && grep -q 'C coin' /tmp/opencode/ux-rc-play.txt)

No items beyond these are planned.
