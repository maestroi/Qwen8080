# M5a Snapshot Loader

The `.sna`/`.z80` boot loaders (M5a): `i8080 spectrum game.sna|game.z80`
starts the machine where it was saved, headless and terminal.

## Formats (verified — World of Spectrum FAQ, fetched this pass)

- **`.sna`** (formats.htm SNA table): 27-byte header — I; HL', DE', BC', AF'
  (words LE); HL, DE, BC, IY, IX; interrupt byte (bit 2 = IFF2, 1=EI/0=DI —
  bit 0 is the EI/DI flip-flop); R; AF, SP; IntMode; BorderColor — then 49152
  RAM bytes (0x4000-0xFFFF). The PC is pushed on the stack by the saver and
  "a RETN command is required to start the program" (formats.htm). GOAL.md
  agrees (bit 2 = IFF2).
- **`.z80`** (z80format.htm, pak21): v1 header is 30 bytes — A, F, BC, HL,
  **PC at 6-7**, SP, I, R (bit 7 insignificant; bit 7 lives in byte 12 bit 0),
  byte 12 flags (bits 1-3 = border, bit 4 = Basic ROM, bit 5 = compressed;
  255 is regarded as 1), DE, BC', DE', HL', A', F', IY, IX, IFF1 byte (27),
  IFF2 byte (28), IM byte (29). **No magic number** — v1 is the default;
  PC = 0 at bytes 6-7 means v2/v3.
- **v1 data**: the 48K follows — compressed (byte 12 bit 5) or plain — the
  compressed stream ends with the marker `00 ED ED 00`.
- **Compression** (verified, z80format.htm): runs of ≥5 equal bytes are coded
  `ED ED xx yy` ("byte yy repeated xx times"); ED runs of ≥2 are coded
  `ED ED 02 ED`; a literal ED directly before a coded run keeps one byte of
  the run literal (`ED 6*00` -> `ED 00 ED ED 05 00`), because the decoder
  reads `ED ED` as a code prefix. Decoder rule implemented: `ED` + non-`ED` =
  two literals; `ED ED` + xx + yy = yy×xx.
- **v2/v3**: same 30-byte header (PC zeroed); the extra-header length (23 for
  v2, 54/55 for v3) follows at byte 30, the real PC at 32-33; then memory
  blocks — 2-byte length (0xFFFF = 16384 uncompressed), page number, data
  (compressed, **no end marker**). 48K pages: **8 -> 0x4000, 4 -> 0x8000,
  5 -> 0xC000** (z80format.htm's page table — this is where GOAL's "pages 8,
  4, 5" comes from; not a monotonic formula).
- **RETN** (ED 4D): pop PC, IFF1 <- IFF2, no flag effect (UM0080; the core's
  0x45|0x4D arm). The `.sna` restart applies the effect directly (PC <- [SP],
  SP += 2) — the loop's sst RETN-family failures at HEAD are adapter gaps
  (RegState cannot initialize IFF1/IFF2), not proven product bugs; the
  `retn_pops_the_pc_and_copies_iff2_to_iff1` test pins the instruction.

## Product (our build: verified by checks/mksnap + sp_snapshot)

- Fix (M5b, 2026-12-19): `load_z80` read B,C from bytes 17-18 — the DE' slot —
  while the spec's BC is bytes 2-3 (C first); fixed (`b: h[3], c: h[2]`) with
  IM masked to byte 29's bits 0-1, pinned by `i8080-cli/tests/sp_z80_bc.rs`
  (crafted file with BC distinct from DE'). The earlier "offsets match
  bit-for-bit" QA claim was wrong on that one slot.

- `i8080-cli/src/spectrum.rs`: `load_snapshot` (extension dispatch),
  `load_sna`/`load_z80`, `z80_decompress` (v1 marker / v2-v3 page limit),
  `run_headless_snapshot`, `is_snapshot_path`; `run_tty_inner` takes the same
  files (machine built from the snapshot, no tape feed). One-line errors,
  exit 1, never a panic (truncated file -> `truncated compressed block`).
- Core surface added for it (ARCHITECTURE.md updated same increment):
  `Cpu::set_sp/set_i/set_r_reg/set_im/set_iff2/set_int_on/set_shadow`
  (DI/EI cannot reach these) and `SpectrumBus::set_border`.
- Fixtures: `checks/mksnap.py` crafts `fixtures/mksnap/hello.sna`/`hello.z80`
  (v1 compressed) from the documented layouts — the program
  `ld a,4; out (0xFE),a; jp self` at 0xC000; the border pixel (checks/px.py)
  reading `0 215 0` proves it ran. M6a will add the `attr` mode.

Related: [[Terminal Tape Feed]], [[Castaway Sp04 Gate]], [[M5b F2 Snapshot Save]].
