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






- [x] fix: the boot console owns the screen: on entry clear the terminal and home the cursor so the sign-on starts at row 1 with no old text above it, and on exit leave the terminal exactly as it was (check: cd /tmp/opencode && /home/openloop/openloop-projects/qwen8080/target/release/i8080 mkdisk --force fixchk.img && printf 'wait 60s A>\nscreen /tmp/opencode/fixscr.txt\nkey C-]\nended\n' | /home/openloop/.local/bin/openloop play --size 100x40 --timeout 60s -- /home/openloop/openloop-projects/qwen8080/target/release/i8080 boot fixchk.img && head -1 /tmp/opencode/fixscr.txt | grep -q '64K CP/M')
- [x] [ux] re-check: after the fix, boot --cpu z80 in a real terminal (openloop play, screen full of old text): row 1 is the sign-on, no old text above it, rows start in column 0, ZEXDOC still runs at A> and returns, Ctrl-C warm-boots, Ctrl-] leaves the terminal exactly as it was.

- [x] M9 Interrupts as UM0080 describes, proven by unit tests (CP/M raises none; a later machine on this core — a Sega Master System — needs mode 1 and NMI): a maskable interrupt in IM 0/1/2 accepted when enabled (the DI/EI flip-flop, EI deferred one instruction), the non-maskable interrupt to 0066h, and I/R register behavior — new i8080-core/tests/z80_int.rs. (check: cargo test -p i8080-core --test z80_int)

## 5. Polish and exact conformance (ACCEPTANCE M8)

- [x] M14 Done state: CI on push and pull request runs build, tests, clippy and fmt, downloads ZEXDOC.COM and ZEXALL.COM from their source URLs and runs outcomes 1–5 headless; a `v*` tag builds the linux x86_64 binary and publishes a GitHub Release with the CHANGELOG section as notes; the README gains a Z80 section (`--cpu z80`, and where to download ZEXDOC/ZEXALL — the URLs, not the files); the tag matches the Cargo.toml version, which has moved to the next minor. (check: ./checks/z08.sh)

## 6. Release play (last item, after the last ACCEPTANCE milestone)

- [ ] M16 Cut the release — the last unmet clause of GOAL's "Done means": the `v0.3.0` GitHub Release is published (linux x86_64 asset `i8080-linux-x86_64`, notes = the `## [0.3.0]` CHANGELOG section, tag == Cargo.toml version enforced by release.yml); the previous goal's precedent is the real `v0.2.0` tag on origin/main, so land open PR #5 first where merge is permitted, then push the `v0.3.0` tag on main; every other rung is measured green (2026-12-14 lead run: `./verify.sh` + `./checks/z01.sh`…`z08.sh` all PASS, each once). (check: gh release view v0.3.0 --json tagName,assets --jq '"\(.tagName) \([.assets[].name] | join(","))"' | grep -q 'v0.3.0.*i8080-linux-x86_64')

- [x] M15 [ux] Release play: a fresh tester, blind to the author's notes, installs the product the way the README says and uses it like a first-time person — puts ZEXDOC.COM and ZEXALL.COM on a disk with `i8080 disk put`, boots `i8080 boot --cpu z80 cpm.img`, runs both at `A>`, quits with Ctrl-] — and judges whether it is what such a person expects (no check: the play is the check)
