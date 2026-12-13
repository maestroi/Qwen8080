# Plan — real CP/M 2.2 boots and is used in the i8080 terminal

Order: the walking skeleton and the MVP come first and are ACCEPTANCE.md's first milestone, M1 — the thinnest path through every module of ARCHITECTURE.md, input to what the user sees: build.rs assembles games/*.asm with i8080-asm, i8080-core's 8080 CPU + CpmBus run a real .COM, i8080-cli prints the verdict and the game plays in the TUI; a real program runs and the game plays, end to end, early — no work precedes it. Then the two early increments — measurement (one check script per ACCEPTANCE milestone) and the pipeline. Then the deepening milestones M2–M8 in ACCEPTANCE.md order, each adding one thing a person can see or run on top of the one before; a session works on an item until its check passes and it may take several sessions, so no milestone is sliced into internal steps. Then polish and exact conformance, M9. The last item is the release play, M10. Item labels follow plan order; M1 is the first item a session works on. Every item's check holds only the one shell command that exits 0 exactly when the milestone is met. `[ux]` items carry no shell check — the play is the check: a fresh tester, blind to the author's notes, runs the real product like a user, judges the experience a person expects from this kind of product, and reports in a headed `## ux/reports/…` section inside NOTES.md. The first `[ux]` sits right after M4, the first milestone that gives a person the product as intended — boot real CP/M and work at `A>` — never after the skeleton, a headless-only picture or setup work.

## 1. Walking skeleton + MVP (ACCEPTANCE M1)


## 2. Early increments — measurement and pipeline


## 3. Deepening — the assembler reads CP/M source, a disk exists, CP/M boots (ACCEPTANCE M2–M4)

- [x] [ux] Boot and work at `A>` like a person: a fresh tester, blind to the author's notes, runs `i8080 mkdisk cpm.img` and `i8080 boot cpm.img` in a real terminal over SSH and works at the prompt as a CP/M user would — `DIR`, `TYPE`, `STAT`, `B:`, Ctrl-C warm boot, Ctrl-] to quit — judging the whole experience a person expects from CP/M on a terminal: sign-on, prompt discipline, output format, key feel, one-line errors, and the terminal left exactly as it was after exit; the play is the check, and the tester records every command, exit code, verdict and the judgment in a headed `## ux/reports/cpm-boot.md` section inside NOTES.md
- [x] fix: selecting a drive with no disk (`B:` when booted with a single image) must print at most one BDOS error per operation and return to the prompt — never a repeating `Bdos Err On B: Bad Sector` flood that Ctrl-C cannot leave (check: printf '100 B:\n100 DIR\n100 A:\n' > /tmp/opencode/fixb.txt && ./target/release/i8080 mkdisk --force /tmp/opencode/fixb.img && timeout 20 ./target/release/i8080 boot --headless --keys /tmp/opencode/fixb.txt /tmp/opencode/fixb.img > /tmp/opencode/fixb.out 2>&1; grep -q '64K CP/M' /tmp/opencode/fixb.out && test "$(grep -c 'Bdos Err' /tmp/opencode/fixb.out)" -le 1)
- [x] [ux] re-check: fresh blind tester in tmux, boot one image, type `B:` then `DIR` — at most one error line, prompt back, session still usable, Ctrl-] exits cleanly

## 4. Deepening — real programs and CP/M's own tools run (ACCEPTANCE M5–M6)

- [x] M5 Real programs run from the prompt: after `i8080 disk put cpm.img TST8080.COM 8080EXM.COM`, typing `TST8080` at `A>` prints `CPU IS OPERATIONAL` and returns to `A>`, and `8080EXM` prints `PASS!` for every group and ends `Tests complete` — proven headless with a key file, no terminal needed (check: ./checks/cpm05.sh)
- [x] M6 CP/M's own tools work on the machine: at `A>`, `ASM DUMP` then `LOAD DUMP` produce a DUMP.COM that matches the shipped DUMP.COM the same way as M2 — bytes over the length of its output, the rest record padding — and `DUMP DUMP.COM` prints its hex (check: ./checks/cpm06.sh)
- [ ] [ux] Use CP/M's tools like a person: a fresh tester, blind to the author's notes, at `A>` edits a small source with `ED`, assembles it with `ASM`, loads it with `LOAD`, runs it, dumps a file with `DUMP`, and tries `STAT`, `REN`, `ERA` and a missing-file case, judging the session as a CP/M user expects — ED's line-editor feel, prompt discipline, one-line errors, nothing lost — and reports in a headed `## ux/reports/cpm-tools.md` section inside NOTES.md; the play is the check

## 5. Deepening — what is written to a disk stays, and the host disk tool (ACCEPTANCE M7–M8)

- [ ] M7 What is written to a disk stays: `ED NOTE.TXT` — `I`, type a line, Ctrl-Z, `E` — quit with Ctrl-], boot again, `TYPE NOTE.TXT` shows the line, and `i8080 disk get cpm.img NOTE.TXT` gives the same text on the host; writes hit the image file when the sector is written, so an emulator killed mid-session loses nothing already written (check: ./checks/cpm07.sh)
- [ ] M8 The host disk tool works on real images: `i8080 disk ls cpm.img` and `disk ls` against a 22srcimg.zip image list files, `disk put`/`disk get` move files between host and image without booting, and a missing or invalid file gives a one-line error and exit 1, never a panic (check: ./checks/cpm08.sh)
- [ ] [ux] Move files in and out like a person: a fresh tester, blind to the author's notes, puts a host file into the image with `disk put`, boots, `TYPE`s it, edits it with `ED`, saves, quits with Ctrl-], gets it back with `disk get` and diffs it against the host copy, and lists a real 22srcimg image with `disk ls` and at the prompt with `B:` — judging the transfer workflow as a person expects — and reports in a headed `## ux/reports/cpm-disk.md` section inside NOTES.md; the play is the check

## 6. Polish and exact conformance (ACCEPTANCE M9)

- [ ] M9 Done — CI on push and pull request builds, tests, runs clippy and fmt, downloads the four CPU test programs, boots a fresh image headless to `A>` and proves the M4–M7 outcomes; a `v*` tag publishes the linux x86_64 binary as a GitHub Release with the CHANGELOG section as notes and the tag matching the Cargo.toml version; README gains a CP/M section — make a disk, boot, the key map Ctrl-C / Backspace / Ctrl-], moving files in and out; CHANGELOG and version move to the next minor version and the release is tagged with it (check: ./checks/cpm09.sh)

## 7. Release play (last item, after the last ACCEPTANCE milestone)

- [ ] M10 [ux] Release play: a fresh tester, blind to the author's notes, installs the product the way the README says and uses it like a first-time person — makes a disk with `i8080 mkdisk`, boots real CP/M with `i8080 boot cpm.img`, works at `A>`: `DIR`, `TYPE`, run a test program, move a file in and out — quits cleanly with Ctrl-], and judges whether it is what such a person expects (no check: the play is the check)
