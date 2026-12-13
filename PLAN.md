# Plan — real CP/M 2.2 boots and is used in the i8080 terminal

Order: the walking skeleton and the MVP come first and are ACCEPTANCE.md's first milestone, M1 — the thinnest path through every module of ARCHITECTURE.md, input to what the user sees: build.rs assembles games/*.asm with i8080-asm, i8080-core's 8080 CPU + CpmBus run a real .COM, i8080-cli prints the verdict and the game plays in the TUI; a real program runs and the game plays, end to end, early — no work precedes it. Then the two early increments — measurement (one check script per ACCEPTANCE milestone) and the pipeline. Then the deepening milestones M2–M8 in ACCEPTANCE.md order, each adding one thing a person can see or run on top of the one before; a session works on an item until its check passes and it may take several sessions, so no milestone is sliced into internal steps. Then polish and exact conformance, M9. The last item is the release play, M10. Item labels follow plan order; M1 is the first item a session works on. Every item's check holds only the one shell command that exits 0 exactly when the milestone is met. `[ux]` items carry no shell check — the play is the check: a fresh tester, blind to the author's notes, runs the real product like a user, judges the experience a person expects from this kind of product, and reports in a headed `## ux/reports/…` section inside NOTES.md. The first `[ux]` sits right after M4, the first milestone that gives a person the product as intended — boot real CP/M and work at `A>` — never after the skeleton, a headless-only picture or setup work.

## 1. Walking skeleton + MVP (ACCEPTANCE M1)


## 2. Early increments — measurement and pipeline


## 3. Deepening — the assembler reads CP/M source, a disk exists, CP/M boots (ACCEPTANCE M2–M4)


## 4. Deepening — real programs and CP/M's own tools run (ACCEPTANCE M5–M6)


## 5. Deepening — what is written to a disk stays, and the host disk tool (ACCEPTANCE M7–M8)

- [x] fix: `disk get` gives back a file's text, not padded bytes — a host text file round-trips through put/get so `diff` against the host copy is clean, while a padded binary's get stays byte-identical (M8) (check: printf 'Host line one.\nHost line two.\n' > /tmp/opencode/uxget.txt; ./target/release/i8080 mkdisk --force /tmp/opencode/uxget.img; ./target/release/i8080 disk put /tmp/opencode/uxget.img /tmp/opencode/uxget.txt; ./target/release/i8080 disk get /tmp/opencode/uxget.img UXGET.TXT -o /tmp/opencode/uxget-got.txt; diff /tmp/opencode/uxget.txt /tmp/opencode/uxget-got.txt)
- [x] [ux] re-check: fresh blind tester repeats the transfer play — put a host text file, boot, TYPE, ED I/line/^Z/bare E, Ctrl-], disk get, diff clean; disk ls on the real 22srcimg and B: DIR at the prompt

## 6. Polish and exact conformance (ACCEPTANCE M9)

- [x] M9 Done — CI on push and pull request builds, tests, runs clippy and fmt, downloads the four CPU test programs, boots a fresh image headless to `A>` and proves the M4–M7 outcomes; a `v*` tag publishes the linux x86_64 binary as a GitHub Release with the CHANGELOG section as notes and the tag matching the Cargo.toml version; README gains a CP/M section — make a disk, boot, the key map Ctrl-C / Backspace / Ctrl-], moving files in and out; CHANGELOG and version move to the next minor version and the release is tagged with it (check: ./checks/cpm09.sh)

## 7. Release play (last item, after the last ACCEPTANCE milestone)

- [x] fix: Backspace erases visibly as the README key map promises — host DEL erases the last typed char at the `A>` prompt with no stray `?` (GOAL: DEL passed as Ctrl-H, erases visibly) (check: tmux kill-session -t uxb 2>/dev/null; tmux new-session -d -s uxb -x 100 -y 40 'exec bash'; ./target/release/i8080 mkdisk --force /tmp/opencode/uxb.img; tmux send-keys -t uxb './target/release/i8080 boot /tmp/opencode/uxb.img' Enter; sleep 3; tmux send-keys -t uxb 'QQ'; sleep 1; tmux send-keys -t uxb BSpace; sleep 1; tmux capture-pane -p -t uxb | grep -q '^A>Q *$'; rc=$?; tmux kill-session -t uxb 2>/dev/null; exit $rc)
- [x] fix: typed case survives into CP/M — a mixed-case line typed into ED saves and TYPEs back with its case, as GOAL's "upper and lower case typed as is" promises (check: tmux kill-session -t uxc 2>/dev/null; tmux new-session -d -s uxc -x 100 -y 40 'exec bash'; ./target/release/i8080 mkdisk --force /tmp/opencode/uxc.img; tmux send-keys -t uxc './target/release/i8080 boot /tmp/opencode/uxc.img' Enter; sleep 3; tmux send-keys -t uxc 'ED C.TXT' Enter; sleep 1; tmux send-keys -t uxc -l 'i'; sleep 1; tmux send-keys -t uxc -l 'MiXeD CaSe'; sleep 1; tmux send-keys -t uxc C-z; sleep 1; tmux send-keys -t uxc 'E'; sleep 1; tmux send-keys -t uxc 'TYPE C.TXT' Enter; sleep 1; tmux capture-pane -p -t uxc | grep -q '^MiXeD CaSe *$'; rc=$?; tmux kill-session -t uxc 2>/dev/null; exit $rc)
- [ ] fix: `disk get` of an ED-written file gives the typed text with no ^Z record padding — GOAL 6's ED-then-get workflow diffs clean against the host copy (check: printf 'line one' > /tmp/opencode/uxg.txt; tmux kill-session -t uxg 2>/dev/null; tmux new-session -d -s uxg -x 100 -y 40 'exec bash'; ./target/release/i8080 mkdisk --force /tmp/opencode/uxg.img; tmux send-keys -t uxg './target/release/i8080 boot /tmp/opencode/uxg.img' Enter; sleep 3; tmux send-keys -t uxg 'ED G.TXT' Enter; sleep 1; tmux send-keys -t uxg 'i'; sleep 1; tmux send-keys -t uxg -l 'line one'; sleep 1; tmux send-keys -t uxg C-z; sleep 1; tmux send-keys -t uxg 'E'; sleep 1; tmux send-keys -t uxg C-]; sleep 1; ./target/release/i8080 disk get /tmp/opencode/uxg.img G.TXT -o /tmp/opencode/uxg-got.txt; diff /tmp/opencode/uxg.txt /tmp/opencode/uxg-got.txt)
- [ ] M10 [ux] Release play: a fresh tester, blind to the author's notes, installs the product the way the README says and uses it like a first-time person — makes a disk with `i8080 mkdisk`, boots real CP/M with `i8080 boot cpm.img`, works at `A>`: `DIR`, `TYPE`, run a test program, move a file in and out — quits cleanly with Ctrl-], and judges whether it is what such a person expects (no check: the play is the check)
