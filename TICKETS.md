# Tickets

User reports from the web UI. The lead files each open `- [ ]` ticket into PLAN.md, marks it `- [~]` with the increment ids, and `- [x]` once they are done and its check passes (or `- [x] wontfix: why`).

- [x] T1 · bug · normal · 2026-12-12 20:19 -> PLAN §3c `- [ ] fix: (T1) the game's braille text renders horizontally mirrored ...` + its `- [ ] [ux] re-check:` line (filed against the existing unchecked fix item — the [ux] game session filed the same defect minutes before the ticket, QA-verified honestly red; no duplicate added per the one-fix-item-while-unchecked-exists rule; the item's checks/title_hud.py against a hardcoded readable "SPACE INVADERS" subsumes the ticket's suggested FONT-MSB-left comparison — see DIRECTION Rulings)
  Title and all game text are drawn mirrored left-to-right: in a real terminal "SPACE INVADERS" reads as backwards letters, and PUSH/START/SCORE show backwards S, P, R, E, N, D (symmetric glyphs like 0, 8, T, O look fine, which hid it). Cause: FONT rows in games/invaders.asm are written MSB-left (E = 1FH,10H,10H,1EH,...: 10H is the left stroke), but DRAWBITS shifts with RAR and draws bit 0 as the leftmost cell. Fix one side so they agree, and fix the FONT comment. Check: a test renders a string such as "SPACE INVADERS" and compares each glyph's pixels on screen with the FONT table read MSB-left (bit 4 = leftmost of the 5 cells); it fails on today's build.

- [x] T2 · bug · urgent · 2026-12-13 20:43 -> PLAN §0 `- [ ] reproduce (T2)`` + `- [ ] fix: (T2)`` (filed 2026-12-13 lead run #21; urgent, above all other unchecked work; closed 2026-12-13 lead run #23 — both increments done (fix dff8f04, QA-PASS), archived to PLAN-archive.md by the loop (9665760); the ticket's check re-run once verbatim at 9665760 rc 0: DIR/STAT/TST8080/TYPE NOTE.TXT consecutive with no Backspace press, one `A>` per command, reference verdicts `A: PIP      COM :` / `CPU IS OPERATIONAL` / `NOTE LINE`)
  Fix the CP/M terminal input handling.
  
  The Microcosm TST8080 diagnostic passes with "CPU IS OPERATIONAL", but interactive CP/M commands require pressing Backspace before typing, and duplicate A> prompts sometimes appear.
  
  Investigate the host terminal, keyboard input queue, emulated console device and CP/M BIOS interface.
  
  - Log incoming keyboard bytes in hexadecimal.
  - Ensure Enter generates exactly one CR (0x0D).
  - Ensure Backspace is handled correctly.
  - Ensure no phantom NUL or stale characters enter the input buffer.
  - Ensure CONST checks input availability without consuming characters.
  - Ensure CONIN consumes exactly one character.
  - Disable host-side local echo if CP/M already handles echo.
  - Add automated regression tests for consecutive commands, empty commands and backspace editing.
  
  Validate by booting CP/M and executing DIR, STAT, TST8080 and TYPE NOTE.TXT consecutively without requiring manual Backspace presses.
  
  Do not modify the CPU implementation unless evidence identifies a CPU defect.

- [x] T3 · bug · urgent · 2026-12-13 23:48 -> PLAN §0 `- [x] reproduce (T3)` + `- [x] fix/rework (T3)` (both done and archived by the loop at 81650de — reproduce green + t3-repro/t3-pace checks added; fix via the split rework item, guest OS3BDOS readidle ends the fn-10 line only on CR + BootBus editing rollback, QA-PASS 2026-12-14 00:25) + `- [x] [ux] re-check (T3)` (filed at fix closure in run #26 per run #25's ruling; blind play done — NOTES.md `## ux/reports/t3-recheck.md`, QA-PASS 2026-12-14 00:37, loop archived it `- [x]` at 016cf0a; lead run #27 re-ran the fix's pace check verbatim rc 0 — DIR/STAT/TYPE NOTE.TXT each typed one key at a time with 0.4 s pauses ran as whole commands, one `A>` each, no `D?` — T3 closed)
  T2 is not fixed: typing at a normal pace in CP/M still fails. In a terminal, run i8080 boot on a fresh disk and type DIR one key at a time, like a person (about a third of a second between keys), then Enter. Every key runs as its own command: the screen shows A>D, D?, A>I, I?, A>R, R? instead of the directory. Only after pressing Backspace first does typing a command work. The T2 fix and its check sent each whole command in one go, which hides this. Done when DIR, STAT and TYPE NOTE.TXT, each typed one key at a time with a pause, run as whole commands with no Backspace press.

- [x] T4 · bug · normal · 2026-12-16 15:16 -> PLAN §3 `reproduce (T4)` + `fix: (T4)` + `[ux] re-check (T4):` (filed 2026-12-16 lead run #27 against the operator's GOAL.md restore 552d9cb + HINTS.md's T4 web-UI ruling; all three green and archived by the loop at f03a341 — fix a8a544d/918516c (`BootBus::wboot_exit`: a genuine warm boot on `basic` ends the session instead of reloading CP/M), re-confirmed verbatim at 60b35db (PROBE-RC=0), blind [ux] re-check 4d36e39 (`.git/openloop-evidence/ux/1216-1825-re-check-T4-a-fresh/`: 1/4/9, LIST three lines, `*BYE` → bare `$` clean line, Ctrl-] rc 0); t4-repro recorded pass 18:18:44 — `*BYE` one key at a time → bash prompt → bare `T4SHELL`, zero `A>` — T4 closed 2026-12-16 lead run #28 on the recorded evidence; the DONE gate re-runs it)
  In `i8080 basic`, typing `*BYE` leaves me at CP/M's `A>` prompt instead of back at my shell; I need Ctrl-] to get out. GOAL says `*BYE` leaves the emulator back at the shell with the terminal as it was.
  Reopened by the user 2026-12-16: the wontfix quoted GOAL.md outcome 2 as a session had rewritten it on 2026-12-15 (4f9c52f changed "returns to the shell prompt" to "returns to CP/M"); the user restored it. `*BYE` must leave the emulator back at the host shell with the terminal as it was. BBCBASIC.COM still ships unmodified: the emulator handles its warm boot. Checks that pin `A>` after `*BYE` (sw02, basic-m2a) follow GOAL.md now.

- [x] T5 · bug · normal · 2026-12-16 15:16 -> PLAN §4 `- [x] reproduce (T5)` + `- [x] fix: (T5)` + `- [x] [ux] re-check (T5):` (all three green 15:35/15:42/15:48 and archived by the loop at 093c932; lead run #26 ran the ticket check once — the full chain mkdisk --hd → dist+HELLO.C put → boot compile → disk get → `i8080 cpm --cpu z80 HELLO.COM` printing `hello, world` — rc 0; `t5_cpm_z80` unit 2 passed; T5 closed 2026-12-16)
  `i8080 cpm --cpu z80 HELLO.COM` (the HELLO.COM HI-TECH C built at `A>`, taken off the hard disk with `i8080 disk get`) prints "i8080: cpm: HELLO.COM: ran but produced no console output" and exits 0; at `A>` on `boot --cpu z80` the same program prints `hello, world`.
