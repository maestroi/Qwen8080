# M5 Snapshot Round Trip

The sp05 gate: F2 mid-Castaway saves, `i8080 spectrum` on the saved .z80
resumes from the same moment, and the crafted .sna/.z80 (M5a) run at boot.
Green at HEAD c489918 (+ docs) — check-script repair only, product untouched.

## The round-trip geometry (verified against the code + measurements)

- F2 is applied BEFORE frame K runs (`apply_key_events` precedes
  `machine.frame()` in both headless loops), so the snapshot catches the
  state before original frame K; resume frame j is original frame K+j-1.
  The keys files must be offset accordingly (O at original 9101 = resume
  frame 2 — an un-offset resume key at frame 1 measured diff 430 > 64, the
  gate's own teeth catching it).
- A and B must land on the same machine time: save run K+D-1 frames (A),
  resume run D frames (B). Measured at K=9100, D=8: diff 0.
- The save must land AFTER the tape load completes (~8955): .z80 carries no
  tape device state (z80format.htm: snapshots "cannot be used to reproduce
  the original tape"), so a mid-load save (PC 0x574 in the ROM loader)
  diverges by ~51% pixels within 100 frames (M5b QA observation, holds).
- The save window must be LIVE (hero held O): with no keys the game screen
  is static (9500 vs 11000 frames identical — our build), so a frozen
  resume would pass a diff clause vacuously. A-vs-no-keys measured 430 > 64
  at (9100, 9108) — inside sp04's live window (8955, 9250).

## The .z80 v1 craft (verified — z80format.htm, .git/openloop-ref)

- v1 = 30-byte header (PC at 6-7, non-zero) + ONE 48K stream: compressed
  (byte-12 bit 5, `00 ED ED 00` end) or plain (bit 5 clear, exactly 49152
  bytes). The 2-byte-length/page/`0xFFFF` block structure is v2/v3 ONLY
  (PC = 0). sp05's original craft mixed a v1 header with block structure —
  invalid; the loader correctly answered `truncated at offset 16421: need
  32761 more bytes` (it reads v1 as one 49152-byte stream). Repaired to a
  plain v1 (49152 bytes, code at 0xC000).
- Gate teeth: SP05_Z80 probe with `ld a,5` (cyan border) → FAIL
  `the z80 snapshot did not run to its green border ('0 215 215')` rc 1;
  the live-window clause fails a frozen resume (430 > 64).

## Product (our build — verified by the checks above, not by a reference)

- `load_z80` plain-v1 path (spectrum.rs:670-677) and the F2 save
  (`save_z80_v1`, [[M5b F2 Snapshot Save]]) were already correct; the
  M5b QA's round-trip diff-0-at-save-moment held, and the resumed game
  reproduces the O-hold movement pixel-exactly (diff 0 at the same machine
  time). The resume's IRQ phase converges after frame 1 (the deferred IRQ
  lands at the next frame start; one handler+work per frame either way) —
  theory from the code, confirmed by the measured diff 0.

Related: [[M5a Snapshot Loader]], [[M5b F2 Snapshot Save]], [[Castaway Sp04 Gate]].