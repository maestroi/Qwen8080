# Notes (older entries: NOTES-archive.md)

## ux/reports/cpm-disk.md
- [ux] Setup (blind, tmux 100x40 from a text-full screen): `--help` rc 0 names mkdisk/disk put/get/ls/boot; `mkdisk /tmp/opencode/ux.img` rc 0; `disk put ux-note.txt` rc 0; `disk ls` -> 9 tools + UX-NOTE.TXT; `boot` -> `64K CP/M 2.2 i8080 0.1.0` + `A>`; `DIR` lists them (01/02).
- [ux] TYPE: CRLF host file renders clean; LF-only host file (what a Linux user writes) staircases right, no warning — GIGO but a person will first think the emulator is broken (03/10).
- [ux] TOP FINDING, confirmed 2x: `ED UX-NOTE.TXT` / `I` / line / ^Z / bare `E` (the documented key) does nothing — no save, no exit, no `A>`; pane shows `: *E` (2nd try echoed the buffer), stray `UX-NOTE.$$$` left; Ctrl-] out, `disk get` -> original 3 lines, edit lost (04-08/11).
- [ux] `disk get` returns NUL-padded bytes: `diff ux-note.txt ux-got.txt` -> `Binary files differ` rc 1 — GOAL 6 "same text on the host" fails even with clean content; fix filed (09).
- [ux] Real image + B: OK: `disk ls fixtures/22srcimg/22src1.img` rc 0 lists OS1BOOT.ASM..STAT.PLM; `boot ux.img 22src1.img`, `B:` -> `B>`, `DIR` lists the 13 B: files; Ctrl-] -> clean prompt, `echo ok` -> ok; 3 s `script -q` raw = 0 ESC[2J (no flicker); boot leaves old shell text above sign-on (known, low) (12/13).
- [ux] Verdicts: M4 met; M7 not met as played (bare E loses edits — blocks the play, fix filed); M8 met for ls/put, get padding a gap (fix filed); this increment's play NOT met. later: M9 (README names line endings). Ranked gaps: (1) bare E no-op, edits lost; (2) disk get NUL padding breaks diff; (3) LF-only TYPE staircase, no warning; (4) screen not owned on entry/exit.
- [ux] Evidence: .git/openloop-evidence/ux/M9-1213-1449-Move-files-in-and-out/01..13; tmux session killed.
