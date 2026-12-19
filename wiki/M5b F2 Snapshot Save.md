# M5b F2 Snapshot Save

F2 saves the running machine as a `.z80` version 1 snapshot (GOAL "How a
person uses it": next to the loaded file, or in the current directory; the
name shown on one line; loading it later continues the moment — the round
trip is M5's sp05 gate, not this item).

## The format (verified — z80format.htm fetched 2026-12-19)

- v1 header (30 bytes), per [[M5a Snapshot Loader]]'s table: A(0), F(1),
  **BC(2-3, LSB — C — first)**, HL(4-5), PC(6-7), SP(8-9), I(10), R(11, bit 7
  not significant — it rides flags bit 0), flags(12: bits 1-3 border, bit 5
  compressed), DE(13-14), BC'(15-16), DE'(17-18), HL'(19-20), A'(21), F'(22),
  IY(23-24), IX(25-26), IFF1(27: 0=DI otherwise EI), IFF2(28), IM(29: bits
  0-1). Then the 48K: `ED ED xx yy` runs (≥5), ED runs ≥2 as `ED ED nn ED`,
  a literal ED before a coded run keeps one literal byte; end marker
  `00 ED ED 00`.
- **our build's loader had BC wrong** (it read bytes 17-18, the DE' slot):
  fixed in the M5b increment, `i8080-cli/tests/sp_z80_bc.rs` pins bytes 2-3
  against a crafted file with BC ≠ DE' (red before: b,c = 0x78,0x56).

## Product (our build)

- `HostKey::Save` (i8080-cli/src/spectrum.rs) — a terminal key the machine
  acts on, never a matrix key: a keys-file `F2` line (`parse_keys`) and the
  tty's crossterm `F(2)`; the headless loops apply it through
  `apply_key_events` (run_headless, run_headless_snapshot,
  run_tape_machine_hooked, run_tty_inner).
- `save_z80_v1(machine, path)`: the header above (R's bit 7 → flags bit 0,
  border → flags bits 1-3, compressed bit 5, `im & 3`) + the 48K via
  `z80_compress` + the end marker. `snapshot_save_path`: the loaded file's
  stem + `.z80`; cwd `snapshot.z80` with no file. stdout: the path on one
  line; a failed save is one line and the run goes on.
- **our build**: tests/sp_f2_save.rs — the header byte-for-byte against the
  spec table, the 48K read back through a decompressor written in the test
  from the spec (never this project's parser), the `load_snapshot` round
  trip, F2 mid-run landing next to the loaded file. Item check green at
  3a5a4bd: stdout `fixtures/castaway/castaway/castawy.z80`, 1329 bytes =
  49152 decompressed, PC 0x0574 (mid-ROM-load at frame 500), reloads OK.
- A mid-run save catches the exact moment: with IFF1 on the PC may sit
  inside the ROM's IM1 handler at the frame boundary (first test draft saved
  PC 0x003D) — a test-craft detail (DI), not a product defect.

Related: [[M5a Snapshot Loader]], [[Castaway Sp04 Gate]].