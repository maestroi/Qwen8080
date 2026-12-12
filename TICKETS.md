# Tickets

User reports from the web UI. The lead files each open `- [ ]` ticket into PLAN.md, marks it `- [~]` with the increment ids, and `- [x]` once they are done and its check passes (or `- [x] wontfix: why`).

- [ ] T1 · bug · normal · 2026-12-12 20:19
  Title and all game text are drawn mirrored left-to-right: in a real terminal "SPACE INVADERS" reads as backwards letters, and PUSH/START/SCORE show backwards S, P, R, E, N, D (symmetric glyphs like 0, 8, T, O look fine, which hid it). Cause: FONT rows in games/invaders.asm are written MSB-left (E = 1FH,10H,10H,1EH,...: 10H is the left stroke), but DRAWBITS shifts with RAR and draws bit 0 as the leftmost cell. Fix one side so they agree, and fix the FONT comment. Check: a test renders a string such as "SPACE INVADERS" and compares each glyph's pixels on screen with the FONT table read MSB-left (bit 4 = leftmost of the 5 cells); it fails on today's build.
