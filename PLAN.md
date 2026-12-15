# Plan — Z80 CPU for the i8080 emulator (quick runner + CP/M machine)

Plan order: walking skeleton (M1), early increments ([checks], [devops]), MVP — a real
program runs on the Z80 (M2–M8), deepen correctness and completeness (M10–M13, then the
interrupt core M9), polish and exact conformance (M14), release play last (M15). Item labels
follow plan order; M1 is the
first item a session works on. The walking skeleton and the MVP are ACCEPTANCE.md's first
milestones (M1 and M2–M3), not work before them. Each `- [ ]` item is one milestone a
person can see or run, with the one shell command that proves it in `(check: ...)`; a
session works on its item until that check passes and may take several sessions.

## 1. Walking skeleton — the `--cpu` flag lives end to end (ACCEPTANCE M1)


## 2. Early increments — measurement and pipeline, before any MVP work



## 3. MVP — real Z80 programs run in the terminal (ACCEPTANCE M2–M3, reached through the rungs M3–M7)










## 4. Deepen correctness and completeness (ACCEPTANCE M4–M7; the interrupt core M9 follows them — it serves no CP/M outcome, GOAL non-goals)








## 5. Polish and exact conformance (ACCEPTANCE M8)


## 6. Release play (last item, after the last ACCEPTANCE milestone)

- [x] fix: TRY-IT.md is older than GOAL.md, so the DONE gate rejects the claim ("DONE claimed but TRY-IT.md is missing or older than GOAL.md; removing DONE") and the loop re-adds the weak `test -s TRY-IT.md` item that passes without refreshing the file — a self-perpetuating churn (seen twice in openloop.log, ~13 min apart). Refresh TRY-IT.md from the current z-gate/play evidence so it is newer than GOAL.md, which stops the churn and lets the DONE claim stand. (check: test -s TRY-IT.md && [ TRY-IT.md -nt GOAL.md ])

- [x] M16 Cut the release — the last unmet clause of GOAL's "Done means": the `v0.3.0` GitHub Release is published (linux x86_64 asset `i8080-linux-x86_64`, notes = the `## [0.3.0]` CHANGELOG section, tag == Cargo.toml version enforced by release.yml); the previous goal's precedent is the real `v0.2.0` tag on origin/main, so land open PR #5 first where merge is permitted, then push the `v0.3.0` tag on main; every other rung is measured green (2026-12-14 lead run: `./verify.sh` + `./checks/z01.sh`…`z08.sh` all PASS, each once). (check: gh release view v0.3.0 --json tagName,assets --jq '"\(.tagName) \([.assets[].name] | join(","))"' | grep -q 'v0.3.0.*i8080-linux-x86_64')

- [x] M15 [ux] Release play: a fresh tester, blind to the author's notes, installs the product the way the README says and uses it like a first-time person — puts ZEXDOC.COM and ZEXALL.COM on a disk with `i8080 disk put`, boots `i8080 boot --cpu z80 cpm.img`, runs both at `A>`, quits with Ctrl-] — and judges whether it is what such a person expects (no check: the play is the check)

- [x] regression [done-gate]: 7 check(s) fail at the DONE claim: `tmux kill-session -t uxt2r 2>/dev/null; tmux new-session -d -s uxt2r -x 100 -y 40 'exec bash'; ./target/release/i8080 mkdisk --force /tmp/opencode/uxt2r.img >/dev/null; tmux send-keys -t uxt2r './target/release/i8080 boot /tmp/opencode/uxt2r.img' Enter; sleep 3; tmux send-keys -t uxt2r 'DIR' Enter; sleep 2; tmux send-keys -t uxt2r 'TYPE ZZZ.NNN' Enter; sleep 2; out=$(tmux capture-pane -p -t uxt2r); tmux kill-session -t uxt2r 2>/dev/null; printf '%s\n' "$out" | grep -q 'A: PIP      COM :' && printf '%s\n' "$out" | grep -q 'NO FILE' && printf '%s\n' "$out" | awk '/^A> *$/{n++; if(n>=2) bad=1; next} {n=0} END{exit bad}'`; `test -s .git/openloop-evidence/ux-game-attempt1.txt`; `tmux kill-session -t uxed 2>/dev/null; tmux new-session -d -s uxed -x 100 -y 40 'exec bash'; ./target/release/i8080 mkdisk --force /tmp/opencode/uxed.img; tmux send-keys -t uxed './target/release/i8080 boot /tmp/opencode/uxed.img' Enter; sleep 3; tmux send-keys -t uxed 'ED T.ASM' Enter; sleep 1; tmux send-keys -t uxed 'I'; sleep 1; tmux send-keys -t uxed 'HELLO' Enter; sleep 1; tmux send-keys -t uxed C-z; tmux send-keys -t uxed 'E' Enter; sleep 1; tmux send-keys -t uxed 'TYPE T.ASM' Enter; sleep 1; tmux capture-pane -p -t uxed | grep -q '^HELLO'; rc=$?; tmux kill-session -t uxed 2>/dev/null; exit $rc`; `tmux kill-session -t uxe 2>/dev/null; tmux new-session -d -s uxe -x 100 -y 40 'exec bash'; ./target/release/i8080 mkdisk --force /tmp/opencode/uxe.img; tmux send-keys -t uxe './target/release/i8080 boot /tmp/opencode/uxe.img' Enter; sleep 3; tmux send-keys -t uxe 'ED T.ASM' Enter; sleep 1; tmux send-keys -t uxe 'I'; sleep 1; tmux send-keys -t uxe 'HELLO' Enter; sleep 1; tmux send-keys -t uxe C-z; sleep 1; tmux send-keys -t uxe 'E'; sleep 1; tmux send-keys -t uxe 'TYPE T.ASM' Enter; sleep 1; tmux capture-pane -p -t uxe | grep -q '^A>TYPE T.ASM' && tmux capture-pane -p -t uxe | grep -q '^HELLO'; rc=$?; tmux kill-session -t uxe 2>/dev/null; exit $rc`; `tmux kill-session -t uxt2f 2>/dev/null; tmux new-session -d -s uxt2f -x 100 -y 40 'exec bash'; mkdir -p /tmp/opencode/t2f; printf 'NOTE LINE\r\n' > /tmp/opencode/t2f/NOTE.TXT; ./target/release/i8080 mkdisk --force /tmp/opencode/uxt2f.img >/dev/null && ./target/release/i8080 disk put /tmp/opencode/uxt2f.img fixtures/TST8080.COM /tmp/opencode/t2f/NOTE.TXT >/dev/null; tmux send-keys -t uxt2f './target/release/i8080 boot /tmp/opencode/uxt2f.img' Enter; sleep 3; tmux send-keys -t uxt2f 'DIR' Enter; sleep 2; tmux send-keys -t uxt2f 'STAT' Enter; sleep 2; tmux send-keys -t uxt2f 'TST8080' Enter; sleep 8; tmux send-keys -t uxt2f 'TYPE NOTE.TXT' Enter; sleep 2; out=$(tmux capture-pane -p -t uxt2f); tmux kill-session -t uxt2f 2>/dev/null; printf '%s\n' "$out" | grep -q 'A: PIP      COM :' && printf '%s\n' "$out" | grep -q 'CPU IS OPERATIONAL' && printf '%s\n' "$out" | grep -q 'NOTE LINE' && printf '%s\n' "$out" | awk '/^A> *$/{n++; if(n>=2) bad=1; next} {n=0} END{exit bad}'`; `tmux kill-session -t uxc 2>/dev/null; tmux new-session -d -s uxc -x 100 -y 40 'exec bash'; ./target/release/i8080 mkdisk --force /tmp/opencode/uxc.img; tmux send-keys -t uxc './target/release/i8080 boot /tmp/opencode/uxc.img' Enter; sleep 3; tmux send-keys -t uxc 'ED C.TXT' Enter; sleep 1; tmux send-keys -t uxc -l 'i'; sleep 1; tmux send-keys -t uxc -l 'MiXeD CaSe'; sleep 1; tmux send-keys -t uxc C-z; sleep 1; tmux send-keys -t uxc 'E'; sleep 1; tmux send-keys -t uxc 'TYPE C.TXT' Enter; sleep 1; tmux capture-pane -p -t uxc | grep -q '^MiXeD CaSe *$'; rc=$?; tmux kill-session -t uxc 2>/dev/null; exit $rc`; `cargo build -q -p i8080-cli --release && mkdir -p fixtures && (test -f fixtures/TST8080.COM || curl -fsSL https://altairclone.com/downloads/cpu_tests/TST8080.COM -o fixtures/TST8080.COM) && ./target/release/i8080 --help | grep -q -- '--cpu' && ./target/release/i8080 --help | grep -Eq '8080.*z80' && { ./target/release/i8080 cpm --cpu ppc README.md >/tmp/z01err.txt 2>&1; test $? -eq 1; } && wc -l </tmp/z01err.txt | grep -qx 1 && grep -Eq '8080.*z80' /tmp/z01err.txt && ./target/release/i8080 cpm --cpu z80 fixtures/TST8080.COM | tail -n 1 | grep -q 'CPU IS OPERATIONAL'`. Run `/home/openloop/.local/bin/openloop gate` first: it runs every acceptance check and lists each that fails. Make them all pass together without weakening any; if two contradict (fixing one breaks another), change the outdated one's files or layout so both hold, and say which in NOTES.md; when they cannot both hold and GOAL.md settles which is right, retire the outdated one by adding `- **<old>** retired (superseded by <new>): <why, quoting GOAL.md>` to CHECKS.md (it holds only while <new> passes). (check: `/home/openloop/.local/bin/openloop gate`)
- [x] regression [try-it]: write TRY-IT.md, the guide a person follows to check this goal themselves: what to install or build, then numbered steps, each with the exact command or keys to type and what they should see (quote the real output or name the screenshot from .git/openloop-evidence it should match), ending with how to quit. Take every step from what the play tests and checks actually ran (their evidence), never from memory, and cover each outcome in GOAL.md's "Success looks like". Run each command yourself before writing it down. (check: `test -s TRY-IT.md`)
- [x] regression [try-it]: write TRY-IT.md, the guide a person follows to check this goal themselves: what to install or build, then numbered steps, each with the exact command or keys to type and what they should see (quote the real output or name the screenshot from .git/openloop-evidence it should match), ending with how to quit. Take every step from what the play tests and checks actually ran (their evidence), never from memory, and cover each outcome in GOAL.md's "Success looks like". Run each command yourself before writing it down. (check: `test -s TRY-IT.md`)