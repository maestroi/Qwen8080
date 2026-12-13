# Plan — real CP/M 2.2 boots and is used in the i8080 terminal

Order: the walking skeleton and the MVP come first and are ACCEPTANCE.md's first milestone, M1 — the thinnest path through every module of ARCHITECTURE.md, input to what the user sees: build.rs assembles games/*.asm with i8080-asm, i8080-core's 8080 CPU + CpmBus run a real .COM, i8080-cli prints the verdict and the game plays in the TUI; a real program runs and the game plays, end to end, early — no work precedes it. Then the two early increments — measurement (one check script per ACCEPTANCE milestone) and the pipeline. Then the deepening milestones M2–M8 in ACCEPTANCE.md order, each adding one thing a person can see or run on top of the one before; a session works on an item until its check passes and it may take several sessions, so no milestone is sliced into internal steps. Then polish and exact conformance, M9. The last item is the release play, M10. Item labels follow plan order; M1 is the first item a session works on. Every item's check holds only the one shell command that exits 0 exactly when the milestone is met. `[ux]` items carry no shell check — the play is the check: a fresh tester, blind to the author's notes, runs the real product like a user, judges the experience a person expects from this kind of product, and reports in a headed `## ux/reports/…` section inside NOTES.md. The first `[ux]` sits right after M4, the first milestone that gives a person the product as intended — boot real CP/M and work at `A>` — never after the skeleton, a headless-only picture or setup work.

## 1. Walking skeleton + MVP (ACCEPTANCE M1)


## 2. Early increments — measurement and pipeline


## 3. Deepening — the assembler reads CP/M source, a disk exists, CP/M boots (ACCEPTANCE M2–M4)


## 4. Deepening — real programs and CP/M's own tools run (ACCEPTANCE M5–M6)


## 5. Deepening — what is written to a disk stays, and the host disk tool (ACCEPTANCE M7–M8)

- [x] [ux] Move files in and out like a person: a fresh tester, blind to the author's notes, puts a host file into the image with `disk put`, boots, `TYPE`s it, edits it with `ED`, saves, quits with Ctrl-], gets it back with `disk get` and diffs it against the host copy, and lists a real 22srcimg image with `disk ls` and at the prompt with `B:` — judging the transfer workflow as a person expects — and reports in a headed `## ux/reports/cpm-disk.md` section inside NOTES.md; the play is the check
- [x] fix: ED's `E` saves and exits to `A>` on the bare key immediately, as real ED does — no Enter required after ^Z, the next keystroke is not swallowed, and the saved file survives to `disk get` (check: tmux kill-session -t uxe 2>/dev/null; tmux new-session -d -s uxe -x 100 -y 40 'exec bash'; ./target/release/i8080 mkdisk --force /tmp/opencode/uxe.img; tmux send-keys -t uxe './target/release/i8080 boot /tmp/opencode/uxe.img' Enter; sleep 3; tmux send-keys -t uxe 'ED T.ASM' Enter; sleep 1; tmux send-keys -t uxe 'I'; sleep 1; tmux send-keys -t uxe 'HELLO' Enter; sleep 1; tmux send-keys -t uxe C-z; sleep 1; tmux send-keys -t uxe 'E'; sleep 1; tmux send-keys -t uxe 'TYPE T.ASM' Enter; sleep 1; tmux capture-pane -p -t uxe | grep -q '^A>TYPE T.ASM' && tmux capture-pane -p -t uxe | grep -q '^HELLO'; rc=$?; tmux kill-session -t uxe 2>/dev/null; exit $rc)
- [x] fix: `disk get` gives back a file's text, not padded bytes — a host text file round-trips through put/get so `diff` against the host copy is clean, while a padded binary's get stays byte-identical (M8) (check: printf 'Host line one.\nHost line two.\n' > /tmp/opencode/uxget.txt; ./target/release/i8080 mkdisk --force /tmp/opencode/uxget.img; ./target/release/i8080 disk put /tmp/opencode/uxget.img /tmp/opencode/uxget.txt; ./target/release/i8080 disk get /tmp/opencode/uxget.img UXGET.TXT -o /tmp/opencode/uxget-got.txt; diff /tmp/opencode/uxget.txt /tmp/opencode/uxget-got.txt)
- [x] [ux] re-check: fresh blind tester repeats the transfer play — put a host text file, boot, TYPE, ED I/line/^Z/bare E, Ctrl-], disk get, diff clean; disk ls on the real 22srcimg and B: DIR at the prompt

## 6. Polish and exact conformance (ACCEPTANCE M9)

- [x] M9 Done — CI on push and pull request builds, tests, runs clippy and fmt, downloads the four CPU test programs, boots a fresh image headless to `A>` and proves the M4–M7 outcomes; a `v*` tag publishes the linux x86_64 binary as a GitHub Release with the CHANGELOG section as notes and the tag matching the Cargo.toml version; README gains a CP/M section — make a disk, boot, the key map Ctrl-C / Backspace / Ctrl-], moving files in and out; CHANGELOG and version move to the next minor version and the release is tagged with it (check: ./checks/cpm09.sh)

## 7. Release play (last item, after the last ACCEPTANCE milestone)

- [ ] M10 [ux] Release play: a fresh tester, blind to the author's notes, installs the product the way the README says and uses it like a first-time person — makes a disk with `i8080 mkdisk`, boots real CP/M with `i8080 boot cpm.img`, works at `A>`: `DIR`, `TYPE`, run a test program, move a file in and out — quits cleanly with Ctrl-], and judges whether it is what such a person expects (no check: the play is the check)
