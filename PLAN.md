# Plan — real CP/M 2.2 boots and is used in the i8080 terminal

Order: the walking skeleton and the MVP come first and are ACCEPTANCE.md's first milestone, M1 — the thinnest path through every module of ARCHITECTURE.md, input to what the user sees: build.rs assembles games/*.asm with i8080-asm, i8080-core's 8080 CPU + CpmBus run a real .COM, i8080-cli prints the verdict and the game plays in the TUI; a real program runs and the game plays, end to end, early — no work precedes it. Then the two early increments — measurement (one check script per ACCEPTANCE milestone) and the pipeline. Then the deepening milestones M2–M8 in ACCEPTANCE.md order, each adding one thing a person can see or run on top of the one before; a session works on an item until its check passes and it may take several sessions, so no milestone is sliced into internal steps. Then polish and exact conformance, M9. The last item is the release play, M10. Item labels follow plan order; M1 is the first item a session works on. Every item's check holds only the one shell command that exits 0 exactly when the milestone is met. `[ux]` items carry no shell check — the play is the check: a fresh tester, blind to the author's notes, runs the real product like a user, judges the experience a person expects from this kind of product, and reports in a headed `## ux/reports/…` section inside NOTES.md. The first `[ux]` sits right after M4, the first milestone that gives a person the product as intended — boot real CP/M and work at `A>` — never after the skeleton, a headless-only picture or setup work.

## 0. Urgent user ticket (T3) — CP/M input at normal typing pace (above all other unchecked work)


## 1. Walking skeleton + MVP (ACCEPTANCE M1)


## 2. Early increments — measurement and pipeline


## 3. Deepening — the assembler reads CP/M source, a disk exists, CP/M boots (ACCEPTANCE M2–M4)


## 4. Deepening — real programs and CP/M's own tools run (ACCEPTANCE M5–M6)


## 5. Deepening — what is written to a disk stays, and the host disk tool (ACCEPTANCE M7–M8)


## 6. Polish and exact conformance (ACCEPTANCE M9)


## 7. Release play (last item, after the last ACCEPTANCE milestone)

- [x] fix: typed case survives into CP/M — a mixed-case line typed into ED saves and TYPEs back with its case, as GOAL's "upper and lower case typed as is" promises (check: tmux kill-session -t uxc 2>/dev/null; tmux new-session -d -s uxc -x 100 -y 40 'exec bash'; ./target/release/i8080 mkdisk --force /tmp/opencode/uxc.img; tmux send-keys -t uxc './target/release/i8080 boot /tmp/opencode/uxc.img' Enter; sleep 3; tmux send-keys -t uxc 'ED C.TXT' Enter; sleep 1; tmux send-keys -t uxc -l 'i'; sleep 1; tmux send-keys -t uxc -l 'MiXeD CaSe'; sleep 1; tmux send-keys -t uxc C-z; sleep 1; tmux send-keys -t uxc 'E'; sleep 1; tmux send-keys -t uxc 'TYPE C.TXT' Enter; sleep 1; tmux capture-pane -p -t uxc | grep -q '^MiXeD CaSe *$'; rc=$?; tmux kill-session -t uxc 2>/dev/null; exit $rc)
- [x] fix: `disk get` of an ED-written file gives the typed text with no ^Z record padding — GOAL 6's ED-then-get workflow diffs clean against the host copy (check: printf 'line one' > /tmp/opencode/uxg.txt; tmux kill-session -t uxg 2>/dev/null; tmux new-session -d -s uxg -x 100 -y 40 'exec bash'; ./target/release/i8080 mkdisk --force /tmp/opencode/uxg.img; tmux send-keys -t uxg './target/release/i8080 boot /tmp/opencode/uxg.img' Enter; sleep 3; tmux send-keys -t uxg 'ED G.TXT' Enter; sleep 1; tmux send-keys -t uxg 'i'; sleep 1; tmux send-keys -t uxg -l 'line one'; sleep 1; tmux send-keys -t uxg C-z; sleep 1; tmux send-keys -t uxg 'E'; sleep 1; tmux send-keys -t uxg C-]; sleep 1; ./target/release/i8080 disk get /tmp/opencode/uxg.img G.TXT -o /tmp/opencode/uxg-got.txt; diff /tmp/opencode/uxg.txt /tmp/opencode/uxg-got.txt)
- [x] M10 [ux] Release play: a fresh tester, blind to the author's notes, installs the product the way the README says and uses it like a first-time person — makes a disk with `i8080 mkdisk`, boots real CP/M with `i8080 boot cpm.img`, works at `A>`: `DIR`, `TYPE`, run a test program, move a file in and out — quits cleanly with Ctrl-], and judges whether it is what such a person expects (no check: the play is the check)

- [x] regression [try-it]: write TRY-IT.md, the guide a person follows to check this goal themselves: what to install or build, then numbered steps, each with the exact command or keys to type and what they should see (quote the real output or name the screenshot from .git/openloop-evidence it should match), ending with how to quit. Take every step from what the play tests and checks actually ran (their evidence), never from memory, and cover each outcome in GOAL.md's "Success looks like". Run each command yourself before writing it down. (check: `test -s TRY-IT.md`)
- [x] fix: TRY-IT.md is gated only by `test -s TRY-IT.md` — file-exists proves little; add checks/tryit.sh asserting the guide's contract with exact strings (build+fetch section; numbered steps each naming the exact command/keys and quoting real output; all seven GOAL "Success looks like" outcomes covered; ends with how to quit with Ctrl-]) and make that script the gate (check: ./checks/tryit.sh)
- [ ] fix: rework the ED keyboard/text path as a whole — one milestone subsuming the separate uppercase-I, mixed-case and byte-exact items, do not re-split — in i8080-cli's terminal key decoding (`key_bits`/`boot_key` in i8080-cli/src/main.rs) and the BIOS console input CONIN route (cpm/BIOS.ASM) that feeds ED: ED's commands and text must be answered exactly as typed — uppercase and lowercase `I` both start insert, typed case survives the ED save round-trip, an ED-written file reads back byte-exact with `disk get` — and the uxe, uxc and uxg ED plays must all pass together with no other check weakened and without the T3 CR crutch returning; NOTES already records the diagnosis and state (2026-12-14 gate re-run: fresh release build, verify OK, gate rc=0, all eleven checks including uxe/uxc/uxg verbatim, modules untouched), so do not re-investigate — run the gate once (background it so the session survives the wait), touch `key_bits`/`boot_key` or CONIN only if a play actually fails, and if every play passes the rework is already in place and the item is met (check: /home/openloop/.local/bin/openloop gate)