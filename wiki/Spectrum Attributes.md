# Spectrum Attributes

The attribute byte (one per 8x8 cell at `0x5800 + 32*(y/8) + x`) and what the
picture must show (M6a). Related: [[M5a Snapshot Loader]] (the .sna fixture
carrier), [[Terminal Tape Feed]] (the tty's coloured text blocks).

- **Attribute layout — verified** (GOAL.md facts + Sinclair BASIC manual ch.16
  ATTR via REFERENCES.md): bit 7 flash, bit 6 bright, bits 3-5 paper x8,
  bits 0-2 ink; colours 0-7 = black, blue, red, magenta, green, cyan, yellow,
  white.
- **Flash timing — verified** (World of Spectrum 48K reference, fetched
  2026-12-19: "Every 16 frames, the ink and paper of all flashing bytes is
  swapped; ie a normal to inverted to normal cycle takes 32 frames"): ink and
  paper swap every 16 frames, 32-frame full cycle. Our render_frame implements
  `(frame/16)%2 == 1` → swap (our build: matches).
- **Bright black is still black — verified** (GOAL.md; Sinclair manual: bright
  makes both colours brighter, black has no brighter form).
- **RGB palette — theory (convention), not a primary-source fact.** The project
  draws with the widely-used emulator table: normal 0/215 per channel
  (black 0,0,0 … white 215,215,215), bright 0/255 (spectrum.rs PALETTE /
  PALETTE_BRIGHT). The primary references we hold (World of Spectrum FAQ,
  Sinclair BASIC manual) define the attribute bits and flash timing but no RGB
  values, and REFERENCES.md holds no table (DIRECTION's parked gap — resolved
  as far as the record allows: the 215/255 pair is the convention the machine's
  own green probe pins; no fetched source contradicts it). Our build: the table
  is pinned by the green M5a probe (`px.py … 1 1` → `0 215 0`) and sp01's paper
  colour — both green gates.
- **M6a fixture and check — our build.** `checks/mksnap.py attr` writes
  `fixtures/mksnap/attr.sna` (looping program, hand-written attribute pattern:
  ink = col%8, paper = (row*3+col)%8, bright on even rows, flash on
  (row+col)%2==0, checkerboard glyph 0xAA/0x55 so ink and paper both show in
  every cell) plus `attr.spec` — the intent, never read back from the emulator.
  `checks/attrs.py` compares the frame-200 screenshot (200//16 = 12, even →
  normal phase) and the frame-216 screenshot (13, odd → swapped) against the
  spec cell by cell; both phases pinned because the 16-frame spacing crosses
  exactly one swap. Seen failing on swapped screenshots and a corrupted spec
  cell (rc 1). The spec's phase contract is hard-coded in attrs.py by design:
  inferring the phase from the pixels would let a wrong product pass.