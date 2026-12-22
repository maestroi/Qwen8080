# ARCHITECTURE
Status: the new plan's milestones M1–M7 are done (v0.4.0); `./verify.sh` green. The Z80 core is complete (ZEXDOC and ZEXALL pass under `--cpu z80`); BBC BASIC ships inside the binary (`basic`), the 4 MB hard disk (`mkdisk --hd`, `boot --cpu z80`) and the HI-TECH C compile-and-run chain all work; `--headless --keys` runs prove every GOAL outcome without a terminal. `Cpu::step` executes the full 8080 instruction set TST8080 exercises — data transfer, arithmetic/logic with the S/Z/AC/P/CY flags, INR/DCR/INX/DCX/DAD, DAA/rotates, branches/calls/returns, stack (PUSH/POP/XTHL/SPHL/PCHL/XCHG) — and never panics on an undefined opcode; `CpmBus` carries the 64K CP/M memory, `run_cpm` runs a loaded program through BDOS fn 0/1/2/6/9/11/12/32, and the `i8080 cpm` subcommand loads a .COM at 0100h, runs it and prints BDOS output ended on a line boundary — one newline appended when the program's last console byte is not one, never for a silent run (one-line error + exit 1 on a file that is not a .COM program — missing, unreadable, empty, oversized, or an extension other than .COM; a valid silent .COM keeps a one-line no-output note + exit 0). M6 added the instruction/cycle counters (`Cpu::instructions`/`Cpu::cycles`, bumped by every `step` and by the runner's emulated events) that let `i8080-cli/tests/m6_counts.rs` assert GOAL.md's exact counts (TST8080 651/4924, 8080PRE 1061/7817), and fixed the one cycle value that differed from the reference tables (R cc not-taken: 5, pastraiser's 8080 opcode table). M7 added the two-pass assembler; M9 the game source + build.rs. The CP/M goal phase (new-plan milestones, CHECKS.md note) adds `mkdisk` at its M3: the `cpm/` system sources + tools below, the `i8080-cli` `mkdisk` subcommand, and the assembler extensions needed to build DRI's OS2CCP/OS3BDOS (SET, DS word/byte, TDOLL `$`-stripping, reserved register symbols, expression register operands). The structure below is real; the CLI's subcommands (`cpm`, `asm`, `mkdisk`, `disk`, `boot`, `basic`, `play`) are all present.
## Crates (cargo workspace, per GOAL.md Constraints)
- `i8080-core` — 8080 CPU (all opcodes, flags S/Z/AC/P/CY, cycle counts) plus three machine buses: CP/M BDOS (CALL 5, fn 0/1/2/6/9/11/12/32), Space Invaders hardware (ROM/RAM/video map, two IRQs, input ports, shift register) and the ZX Spectrum 48K `SpectrumBus` (16K ROM / 48K RAM map, keyboard + EAR on even ports, one IM1 interrupt per `SP_FRAME_TSTATES` = 69,888 T-states). No I/O, no CLI.
- `i8080-asm` — two-pass assembler: Digital Research source as written (M2) — Intel mnemonics, ORG/EQU/DB/DW/DS/END/IF/ELSE/ENDIF/TITLE, labels (colon or bare, alone-on-a-line legal), `;` comments, `!` statement separators, DR operators NOT/AND/OR/SHL/SHR/MOD, `$` = location counter, `'A'` char literals, case-insensitive, source ends at the first Ctrl-Z; errors name line and problem. The CP/M goal phase's M3 extends it just enough to build DRI's system: `SET` (EQU-like, deferred when forward-referencing), `DS WORD`/`DS BYTE`, eager-then-deferred EQU evaluation, TDOLL `$`-stripping inside names/numbers (`bdos$inr` → `bdosinr`, labels too), reserved single-char register symbols A=7,B=0,C=1,D=2,E=3,H=4,L=5,M=6 (TV1/CHAR1 in AS4SEAR.ASM, verified against the shipped CPM.SYS), register operands evaluated as expressions (`mov arecl,m` with `arech equ b`), and 16-bit wrap for word operands.
- `i8080-cli` — the `i8080` binary plus a lib target (src/lib.rs) holding the testable core: `cpm [--cpu 8080|z80]` runner (Z80 plan M1: the flag selects `i8080_core::CpuKind`; an unknown value is a one-line error naming both values, exit 1, before the file checks) — streams the program's console output as it is produced (stdout is the bus sink; banner and each line live, no end-loaded dump), ended on a line boundary, `asm`, `mkdisk` (CP/M goal phase M3: src/mkdisk.rs builds the 256,256-byte system image and writes it, refusing to overwrite without `force`), `disk put` (CP/M goal phase M5: src/disk.rs stores host files in an image — directory entry + data at the mapped blocks, existing names replaced), `disk get` (CP/M goal phase M6: src/disk.rs extracts an image file back to the host — record-aligned rc*128 bytes, `-o out`/positional out or the normalized NAME.TYPE in the cwd), `disk ls` (CP/M goal phase M8: src/disk.rs lists the image's directory files without booting), `boot` (CP/M goal phase M4: src/boot.rs runs the real CP/M 2.2 on a 64K BootBus behind the BIOS's `pc*` ports — `[--cpu 8080|z80]` from M11 selects the core exactly as `cpm --cpu` does; terminal session with Ctrl-C warm boot / Ctrl-] quit, or the headless keys-file run; `--trace-keys` logs every incoming keyboard byte in hex on stderr — T2), bare TUI game list, `play` (interactive + `--headless --frames --screenshot --keys` from M12), the `Machine` frame driver and the braille renderer, terminal setup/teardown. `spectrum` (the `i8080 spectrum` subcommand, dispatched in `src/main.rs` `run_spectrum` onto `src/spectrum.rs` over the core's `SpectrumBus`/`SpectrumMachine`: terminal session by default, `--headless` and `--graphics` front-ends — see the ZX Spectrum section below), `tape_tap` (Spectrum plan M3a-1: src/tape_tap.rs parses a `.tap` — 2-byte LE length, flag 0x00/0xFF, XOR checksum, 17-byte header — as a `TapReader` block iterator + `parse_header`, pure parsing the M3a-2 EAR feed consumes; `tape_feed` (Spectrum plan M3a-2a: src/tape_feed.rs renders a `.tap` as the Sinclair tape waveform — 2168-T leader pulses, 735-T sync, 855/1710-T bit pulses — as a T-state-anchored edge timeline the machine samples per step through `SpectrumBus::set_ear` (IN 0xFE bit 6) in `run_budget`; `spectrum.rs`'s `run_headless_tape` types the boot autostart `LOAD ""` and feeds the first pair anchored so the ROM's own loader locks onto it; M4a adds `PairFeed` (src/spectrum.rs): each later block pair stays idle-high until the ROM's loader is entered (the LD_WAIT head at 056B/056C, the entry every `LOAD` takes), then its leader starts there — the game's LOADs come at data-dependent moments a static anchor misses; M5a adds the snapshot boot (src/spectrum.rs `load_snapshot`/`run_headless_snapshot`/`is_snapshot_path`): `.sna` — the 27-byte header (I; HL', DE', BC', AF'; HL, DE, BC, IY, IX; interrupt byte bit 2 = IFF2, bit 0 = EI; R; AF, SP; IntMode; BorderColor) + 49152 RAM, PC on the stack restarted with the RETN effect (pop PC, SP += 2); `.z80` — v1's 30-byte header with the PC at bytes 6-7 (PC = 0 -> v2/v3: extra-header length at 30, PC at 32-33, then memory blocks — 2-byte length, 0xFFFF = 16384 uncompressed — page number, data; pages 8/4/5 at 0x4000/0x8000/0xC000; the `ED ED xx yy` compression; v1 ends `00 ED ED 00`); the terminal session takes the same files (run_tty_inner dispatches on the extension; the session draws the machine's picture as coloured text blocks — `block_grid`: the 256x192 bitmap in a 64x24 grid of 4x8-px cells, one block glyph per cell in the attribute ink/paper with the flash swap, `redraw` emitting the changed cells — M6b: `--graphics` sends the `render_frame` RGB frame (352x288, border included) as real pixels instead, `graphics::spectrum_kitty_frame`/`spectrum_sixel_frame`, TERM picks, letterboxed to the terminal); M5b adds the save side: F2 — a host key (`HostKey::Save`: a keys-file `F2` event and the tty's F(2), never a matrix key) — writes the running machine as a .z80 v1 (`save_z80_v1`: the 30-byte header per z80format.htm, the 48K `ED ED xx yy`-compressed and ended `00 ED ED 00`) to the loaded file's stem + `.z80` (`snapshot_save_path`; cwd `snapshot.z80` with no file) and prints its name on one line; `load_z80` reads BC from bytes 2-3 (C first) and masks IM to bits 0-1 — the spec's slots).)
- `games/` — game `.asm` sources committed; `i8080-cli`'s build.rs assembles them with `i8080-asm` into OUT_DIR; `.bin` never committed.
- `cpm/` — the CP/M 2.2 system `mkdisk` writes (committed, LICENSES.md): DRI's OS2CCP.ASM (org E400h) with changed ORG only, and OS3BDOS.ASM (org EC00h — its `bios equ ($ and 0ff00h)+100h` then lands the BIOS at FA00h) with the ORG change plus two small fixes beyond it: `diocomp` sets dcnt=enddir (`call set$end$dir`, 3 bytes) on a disk error, so the failed read ends the directory scan and one operation prints one error — DRI's persub "ignore the error" continuation otherwise re-reads the same failing record forever: a drive with no disk (`B:` on a single-image boot) printed one `Bdos Err On B: Bad Sector` per directory entry, a flood Ctrl-C could not leave (fix item, ruling in NOTES.md); and fn 10's `readn0` ends the line on `ctlz` as well as CR/LF (`readzf` stores the char, then `readen`), so ED's documented `<ENDFILE>`-terminated commands work — a stray ^Z otherwise glued the next command onto its line, where ED's one-line error ate it (fix item, ruling in NOTES.md); CBIOS.ASM as the structural reference, this project's own BIOS.ASM (64K: 17 vectors at FA00h, the 8" skew/DPB tables, wboot's 44-sector load, and the console/disk I/O handlers talking to the emulator through the `pc*` ports — M4), and `tools/` with the nine DRI .COMs (PIP, ED, ASM, LOAD, STAT, DDT, DUMP, SUBMIT, XSUB) from cpm22-b.zip.
## ZX Spectrum 48K (`i8080 spectrum`)

The Spectrum work is split the same way as the other machines: hardware in
`i8080-core`, front-ends and file formats in `i8080-cli`. Every piece below
is named once here with the file that holds it, so a reader can find it
without grepping the tree.

- **Entry point — `i8080-cli/src/main.rs`:** `run_spectrum(args)` parses
  `--headless`, `--graphics`, `--frames N`, `--screenshot out.png` and
  `--keys keys.txt` plus at most one positional file, and rejects
  `--graphics` together with `--headless` (pixels need a terminal; headless
  writes a PNG) and a non-terminal session, each as a one-line error and
  exit 1. With no positional it boots the embedded ROM; a positional is
  dispatched by extension (see snapshots below) or treated as a `.tap`.
  `usage_text` documents the same shape.
- **Machine — `i8080-core/src/lib.rs` (`SpectrumBus`) and
  `i8080-cli/src/spectrum.rs` (`SpectrumMachine`):** `SpectrumBus`
  implements the core `Bus` trait over a 16K ROM at `0000-3FFF` and 48K RAM
  at `4000-FFFF`: any even port reads the keyboard half-row selected by the
  zero bits of A8–A15 (bits 0–4, 0 = pressed, rows ANDed) with bit 6 = EAR
  tape input and bits 5/7 = 1, odd ports read the open bus `0xFF`, and an
  even-port `OUT` sets the border from bits 0–2. `note_cycles` queues one
  IM1 interrupt per `SP_FRAME_TSTATES` (69,888). Its accessors are
  `new`, `set_key`/`saw_key`, `set_ear`, `set_scr_hold`, `take_irq`,
  `note_cycles`, `set_border`/`border` and the renderer's `peek`.
  `SpectrumMachine` (`src/spectrum.rs`) pairs a `CpuKind::Z80` `Cpu` with a
  `SpectrumBus` and an optional `TapeFeed` (`ear_feed`); `new(rom)`,
  `set_ear_feed(feed)`, `run_budget(cycles)` (samples the feed into
  `set_ear` per step and serves the queued IM1 interrupt when IFF1 is on)
  and `frame()` (one `SP_FRAME_TSTATES` budget). The ROM itself is the
  embedded `SP48_ROM` (`include_bytes!("../../roms/48.rom")`); the picture
  geometry is `FRAME_W`/`FRAME_H` (352×288) and `BORDER` (48).
  `render_frame(&SpectrumBus, frame)` renders that 352×288 RGB frame
  (256×192 screen in its 48px border, attribute flash swapping ink/paper
  every 16 frames); `block_grid` renders the same screen as the tty's
  `BLOCK_COLS`×`BLOCK_ROWS` (64×24) `BlockCell` text-block grid.
- **Headless front-end — `i8080-cli/src/spectrum.rs`:** `run_headless`
  boots `SpectrumMachine::new`, applies frame-numbered `parse_keys` events
  before each frame and writes the final `render_frame` PNG via the crate's
  `png_rgb`. `run_headless_tape` (via `run_headless_tape_tuned` and
  `TapeTuning`/`autostart_events`) types `LOAD ""` then `RUN`, feeds the
  tape through EAR and writes the same PNG; `run_headless_snapshot` is the
  snapshot analogue (below). `parse_keys` reads `<frame> <key>
  <press|release>` (`F2` is the host `HostKey::Save`, not a matrix key).
  Test/sweep helpers over the same pipeline are `run_tape_to_machine`,
  `run_tape_machine_hooked`, `tape_code_loaded`, `tape_first_load_ok` and
  `screen_text`.
- **Terminal front-ends — `i8080-cli/src/spectrum.rs`:** `run_tty` (bare
  session) and `run_tty_tape` both go through `run_tty_taped` into
  `run_tty_inner`, which takes a `graphics: bool`. Without `--graphics` it
  draws the changed `block_grid` cells (`redraw`/`cell_sgr`); with
  `--graphics` it draws the same `render_frame` RGB frame as real pixels —
  `graphics::spectrum_kitty_frame` on kitty, `graphics::spectrum_sixel_frame`
  otherwise (`graphics::is_kitty` picks by `TERM`, in
  `i8080-cli/src/graphics.rs`). `FramePacer`/`TTY_FRAME_NS` paces one frame
  per 19.968 ms; Ctrl-] (`is_quit_key`) quits from anywhere, and F2 calls
  `save_z80_v1`. A tape argument feeds the machine exactly as the headless
  tape run does (first pair anchored, later pairs via `PairFeed`, armed at
  the `RUN` frame); a `.sna`/`.z80` argument boots a snapshot instead.
- **Tape loaders — `i8080-cli/src/tape_tap.rs` and
  `i8080-cli/src/tape_feed.rs`:** `tape_tap` is pure parsing: `TapReader`
  iterates a tape's bytes as `TapBlock`s (2-byte LE length, flag
  `0x00`/`0xFF`, XOR checksum) via `Iterator::next`, with `next_raw` yielding
  the verbatim flag+data+parity body for the feed; `parse_header` parses a
  header block's 17 bytes into `TapHeader`, and `TapError` reports
  truncated/bad-checksum/bad-flag/short-header blocks. `tape_feed` turns
  the tape into the waveform the ROM's loader decodes: `TapeFeed::new` /
  `TapeFeed::new_blocks` (per-block `BlockSpec` leader-edge/sync-gap
  tuning, `split_tap` splits a tape after `n` blocks) build a T-state edge
  timeline (2168-T leader pulses, 735-T sync, 855/1710-T bit pulses) that
  `SpectrumMachine::run_budget` samples with `ear_at`/`sample` into
  `SpectrumBus::set_ear` (IN 0xFE bit 6). `PairFeed` (private, in
  `src/spectrum.rs`) holds each later block pair idle-high until the ROM
  enters its loader (PC `0x056B`/`0x056C`) and then starts that pair's
  leader there.
- **Snapshot loaders — `i8080-cli/src/spectrum.rs`:** `load_snapshot(rom,
  path)` dispatches on the extension: `is_snapshot_path` matches `.sna` and
  `.z80`; `load_sna` restores the 27-byte-header + 48,152-byte RAM form
  (PC popped from the stack, RETN effect) and `load_z80` restores `.z80`
  v1 (30-byte header, `ED ED xx yy` compression, `00 ED ED 00` end) and
  v2/v3 (extra-header length, PC at 32–33, memory blocks by page) forms,
  into a fresh `SpectrumMachine`. The save side is `save_z80_v1` writing a
  `.z80` v1 from a running `SpectrumMachine` to `snapshot_save_path`
  (the loaded file's stem + `.z80`, else `snapshot.z80` in the cwd).
  Both headless and tty entry points dispatch on `is_snapshot_path`.
- **New core interfaces the Spectrum work added — `i8080-core/src/lib.rs`:**
  `SpectrumBus`/`SP_FRAME_TSTATES` above, plus the `Cpu` snapshot-restore
  surface the `.sna`/`.z80` loaders use: `set_state`/`get_state`
  (`RegState`), `set_i`, `set_r_reg`, `set_im`, `set_iff2`, `set_int_on`,
  `set_shadow` and their readers `i`, `r`, `im`, `iff2`, `shadow_regs`
  (and `set_pc` for the v2/v3 PC). The CLI-side additions are the
  `spectrum`, `tape_tap` and `tape_feed` modules in `src/lib.rs`, and
  `graphics::spectrum_kitty_frame` / `graphics::spectrum_sixel_frame` in
  `src/graphics.rs` for the `--graphics` front-end.

## Interfaces (the only cross-crate surface)
```rust
// i8080-core
pub trait Bus { fn read(&mut self, addr: u16) -> u8; fn write(&mut self, addr: u16, v: u8);
    fn in_port(&mut self, port: u8) -> u8;  /* default 0xFF — open bus */
    fn out_port(&mut self, port: u8, v: u8); /* default: ignored */ }
pub enum CpuKind { I8080, Z80 } /* --cpu selection; the Z80 core is complete (ZEXDOC and ZEXALL pass under --cpu z80) and 8080 code runs unchanged on it */
pub struct Cpu { /* pc, sp, a, b..h, flags, instruction+cycle counters, int_on/ei_pending, kind */ }
pub struct RegState { /* test-only whole-register-file snapshot: pc sp a f b c d e h l ix iy; f in psw() encoding (S Z Y H X P N C, bits 7..0) */ }
impl Cpu { pub fn new() -> Cpu; pub fn with_kind(kind: CpuKind) -> Cpu; pub fn kind(&self) -> CpuKind; /* + reset (keeps kind) */ pub fn reset(&mut self); pub fn step<B: Bus>(&mut self, bus: &mut B) -> u8; /* cycles used; bumps both counters */ pub fn pc(&self) -> u16; /* + sp, a, b..l read accessors */ pub fn instructions(&self) -> u64; pub fn cycles(&self) -> u64; /* since creation/reset */
    pub fn int_enabled(&self) -> bool; /* DI/EI flip-flop; power-on off */
    pub fn int_ack<B: Bus>(&mut self, bus: &mut B, target: u16); /* push pc, jump, RST-sized (11/1) */
    pub fn request_irq(&mut self, vector: u8); /* M9: assert the maskable line, vector = the device's INTA byte */ pub fn request_nmi(&mut self); /* M9: assert the NMI line */
    pub fn irq_pending(&self) -> bool; pub fn nmi_pending(&self) -> bool; /* M9: lines still asserted */
    pub fn service_irq<B: Bus>(&mut self, bus: &mut B) -> bool; /* M9: accept pending lines as hardware samples them — NMI first (0066h, IFF untouched), then maskable only while IFF1 (IM 0: vector & 38h, IM 1: 0038h, IM 2: the word read from the vector table at (I<<8)|vector); acceptance clears IFF1, keeps IFF2; R increments per opcode fetch */
    pub fn set_state(&mut self, st: &RegState); pub fn get_state(&self) -> RegState; /* M10: state injection/extraction for the SingleStepTests adapter (examples/sst_adapter.rs, test-only — the CLI/CPM paths never use it; needed because the adapter sets a whole register file per case and only set_a/set_pc were public) */ pub fn set_sp(&mut self, v: u16); pub fn set_pc(&mut self, v: u16); pub fn i(&self) -> u8; pub fn r(&self) -> u8; pub fn im(&self) -> u8; pub fn iff2(&self) -> bool; pub fn shadow_regs(&self) -> (u16, u16, u16, u16); /* inverses/readers of the snapshot-restore setters below (A<<8|F etc., F in psw() encoding) — the save side, save_z80_v1 */ pub fn set_i(&mut self, v: u8); pub fn set_r_reg(&mut self, v: u8); pub fn set_im(&mut self, v: u8); pub fn set_iff2(&mut self, on: bool); pub fn set_int_on(&mut self, on: bool); pub fn set_shadow(&mut self, af: u16, bc: u16, de: u16, hl: u16); /* Spectrum M5a: the snapshot boot's restore surface — DI/EI cannot reach I/R/IM/IFF1-at-will/IFF2/the shadow set; f2 in the psw() encoding; SpectrumBus::set_border likewise (the saved border byte, OUT 0xFE semantics); load_snapshot's .sna/.z80 loaders in i8080-cli/src/spectrum.rs are the only users */ }
pub struct CpmBus { /* 64K memory, program at 0100h */ pub out: Vec<u8>, pub halted: bool } // impl Bus; pub fn load(&mut self, code: &[u8]); pub fn set_sink(&mut self, sink: Box<dyn Write>) /* streams every recorded console byte to `sink` as it is produced (CR/LF-flushed); `out` stays complete — the quick-runner's streaming fix item; write errors ignored, sink is a display */; BDOS fn 2/6/9 print (NUL never recorded — the console is terminal-like); fn 1/11 answer "no console input" (A=0 — the runner has none); fn 12 returns the version word (HL=0022h, A=0x22 — CP/M 2.2, the HI-TECH C startup's gate); fn 32 the user number (A=0); fn 0 or PC==0 halts
pub fn run_cpm(cpu: &mut Cpu, bus: &mut CpmBus) -> u64; // start at 0100h, step, intercept CALL 5 (BDOS), return cycles == cpu.cycles(); each intercepted trap counts 2 instructions/20 cycles and a 0000h halt 1/10 (the superzazu accounting GOAL.md's exact counts come from)
pub const SI_FRAME_CYCLES: u64 = 33_280; // 1.9968 MHz / 60 fps (GOAL.md "about 33,000 cycles per frame")
pub const SI_IRQ1_CYCLES: u64; // line 96 of 224 within the frame = SI_FRAME_CYCLES*96/224
pub struct SiBus { /* ROM 0000-1FFF (writes ignored), work RAM 2000-23FF mirrored from 4000, video RAM 2400-3FFF, open bus elsewhere */ }
impl SiBus { pub fn new(rom: &[u8]) -> SiBus; /* zero-padded to 8K */
    pub fn set_inputs(&mut self, bits: u8); /* port-1 key pulses: coin/2P/1P/fire/left/right, consumed by the next port-1 read */
    pub fn take_irq(&mut self) -> Option<u8>; /* 0xCF (line 96) or 0xD7 (frame end), once per crossing */
    pub fn note_cycles(&mut self, total: u64); /* runner feeds cpu.cycles(); queues crossed IRQs */
    pub fn vram(&self, addr: u16) -> u8; /* renderer peek */ }
// ports: in 1 = pulses|0x08 (bit 3 always 1, active high), in 2 = DIP config, in 3 = (shift_reg >> (8 - offset)) & 0xFF;
// out 2 = shift offset (bits 0-2), out 4 = shift data (reg = (v<<8) | (reg>>8)), out 3/5/6 = sound/watchdog, ignored.
pub const SP_FRAME_TSTATES: u64 = 69_888; // ZX Spectrum 48K frame: (64+192+56) lines x 224 T-states, one IM1 interrupt per frame
pub struct SpectrumBus { /* 16K ROM 0000-3FFF (writes ignored), 48K RAM 4000-FFFF, border, 8 keyboard half-rows, EAR level */ }
impl SpectrumBus { pub fn new(rom: &[u8]) -> SpectrumBus; /* zero-padded to 16K */
    pub fn set_key(&mut self, row: u8, bit: u8, pressed: bool); /* row 0-7 = A8-A15, bit 0-4; pressed stays until released */
    pub fn saw_key(&self) -> bool; pub fn set_ear(&mut self, on: bool); /* IN 0xFE bit 6, quiet reads 0 */
    pub fn set_scr_hold(&mut self, on: bool); /* reload ROM SCR-CT 0x5C8C at frame boundaries once set */
    pub fn take_irq(&mut self) -> Option<u8>; /* 0x38 once per frame boundary crossed */
    pub fn note_cycles(&mut self, total: u64); /* queues frame IRQs since the previous call */
    pub fn set_border(&mut self, v: u8); pub fn border(&self) -> u8; /* bits 0-2 of the last even-port OUT */
    pub fn peek(&self, addr: u16) -> u8; /* renderer peek, 0 outside ROM/RAM */ }
// ports: even ports in = keyboard row (bits 0-4, AND of selected rows) | 0x80 | 0x20 | EAR<<6; odd ports = 0xFF; even out = border bits 0-2, MIC/EAR ignored.
// i8080-asm
pub struct AsmError { pub line: usize, pub msg: String }
pub fn assemble(source: &str, org: u16) -> Result<Vec<u8>, AsmError>;
// i8080-cli lib (src/lib.rs — the binary's testable core; M10)
pub const GRID_COLS: usize = 112; pub const GRID_ROWS: usize = 64; // braille 2x4 cells of the 224x256 picture
pub struct Machine { pub cpu: Cpu, pub bus: SiBus }
impl Machine { pub fn new(rom: &[u8]) -> Machine; /* 8080 */
    pub fn with_kind(rom: &[u8], kind: CpuKind) -> Machine; /* `play --cpu z80` */
    pub fn run_budget(&mut self, cycles: u64); /* step until `cycles` consumed; serves IRQs when enabled */
    pub fn frame(&mut self); /* one video frame: run_budget(SI_FRAME_CYCLES) */ }
pub fn render_grid(bus: &SiBus) -> Vec<Vec<char>>; /* 64x112 braille; VRAM row 0 = grid bottom (byte 2400 lower-left, 3FFF upper-right), bit i = braille dot i+1 (U+2800 + byte) */
pub fn fit_grid(grid: &[Vec<char>], cols: u16, rows: u16) -> Vec<Vec<char>>; /* letterbox fit of the picture into a cols x (rows-1) area (the status line owns the last row): one uniform scale for both axes, the limiting axis fills and the spare axis is centred with blank cells — identity at 112x65, empty when there is no picture area */
pub mod graphics; /* `play --graphics` and `spectrum --graphics`; TERM picks the emitter (is_kitty) */
pub fn kitty_frame(grid: &[Vec<char>], cols: u16, rows: u16) -> Vec<u8>; /* the 224x256 picture as the kitty APC protocol: f=100 PNG (png_grayscale, now pub) in <=4096-byte base64 chunks (m=1/0), a=T placed at home with C=1 (cursor stays), z=-1 (under text), c x r letterbox scaling, i=1 replacing each frame, q=2 quiet */
pub fn sixel_frame(grid: &[Vec<char>], cols: u16, rows: u16) -> Vec<u8>; /* the same picture as a DCS sixel: integer upscale at an assumed 8x16 cell size clamped 1..=6, monochrome black/white registers, sixel bit 0 = top pixel, `!N` RLE for runs of 4+ */
pub fn spectrum_kitty_frame(rgb: &[u8], w: u32, h: u32, cols: u16, rows: u16) -> Vec<u8>; /* M6b: the Spectrum RGB frame (352x288, border included — the headless screenshot's own pixels) as the kitty APC file transfer: f=100 RGB PNG (crate::png_rgb) written to a per-process temp file, the payload the base64 of its path, c x r letterbox placement, i=1 replace, q=2 quiet */
pub fn spectrum_sixel_frame(rgb: &[u8], w: u32, h: u32, cols: u16, rows: u16) -> Vec<u8>; /* M6b: the same frame as a colour sixel DCS: register 0 black background, one `#n;2;r;g;b` register per distinct frame colour (<=16), per 6-row band the black plane then one plane per register (`?` where the column has none, `!N` RLE), integer letterbox upscale k clamped 1..=6 */
pub fn run_headless(rom: &[u8], frames: u64, screenshot: &Path, keys: Option<&Path>, kind: CpuKind) -> Result<(), String>;
// i8080-cli lib (src/spectrum.rs — ZX Spectrum 48K; main.rs `run_spectrum` dispatches here)
pub const SP48_ROM: &[u8]; /* embedded 48K ROM (include_bytes! roms/48.rom) */
pub const FRAME_W: u32 = 352; pub const FRAME_H: u32 = 288; pub const BORDER: u32 = 48; /* 256x192 screen + border */
pub const BLOCK_COLS: usize = 64; pub const BLOCK_ROWS: usize = 24; /* tty text-block grid */
pub struct SpectrumMachine { pub cpu: Cpu, pub bus: SpectrumBus, pub ear_feed: Option<TapeFeed> }
impl SpectrumMachine { pub fn new(rom: &[u8]) -> SpectrumMachine; /* Z80 + SpectrumBus, power-on */
    pub fn set_ear_feed(&mut self, feed: TapeFeed); pub fn run_budget(&mut self, cycles: u64); /* samples ear_feed via set_ear per step, serves IM1 when IFF1 on */
    pub fn frame(&mut self); /* run_budget(SP_FRAME_TSTATES) */ }
pub fn render_frame(bus: &SpectrumBus, frame: u64) -> Vec<u8>; /* 352x288 RGB, flash swap every 16 frames */
pub fn block_grid(bus: &SpectrumBus, frame: u64) -> Vec<BlockCell>; /* tty picture: glyph + ink/paper/bright per 4x8 cell */
pub enum HostKey { Save } /* F2: snapshot save, never a matrix key */
pub struct KeyEvent { pub frame: u64, pub row: u8, pub bit: u8, pub pressed: bool, pub host: Option<HostKey> }
pub fn parse_keys(path: &Path) -> Result<Vec<KeyEvent>, String>; /* '<frame> <key> <press|release>'; F2 -> HostKey::Save */
pub fn run_headless(rom: &[u8], frames: u64, screenshot: &Path, keys: Option<&Path>) -> Result<(), String>; /* boot, scripted keys, final render_frame PNG */
pub fn run_headless_tape(rom: &[u8], frames: u64, screenshot: &Path, tape: &Path, keys: Option<&Path>) -> Result<(), String>; /* LOAD ""/RUN autostart, tape via EAR; run_headless_tape_tuned adds TapeTuning */
pub fn run_headless_snapshot(rom: &[u8], frames: u64, screenshot: &Path, keys: Option<&Path>, file: &Path) -> Result<(), String>; /* snapshot boot, then run_headless's frame loop */
pub fn load_snapshot(rom: &[u8], path: &Path) -> Result<SpectrumMachine, String>; /* dispatch on extension: .sna (load_sna) / .z80 (load_z80, v1 + v2/v3) */
pub fn is_snapshot_path(path: &Path) -> bool; /* .sna or .z80, case-insensitive — headless and tty dispatch on it */
pub fn save_z80_v1(machine: &SpectrumMachine, path: &Path) -> Result<(), String>; /* F2: .z80 v1, ED ED compression, 00 ED ED 00 end */
pub fn snapshot_save_path(loaded: Option<&Path>) -> std::path::PathBuf; /* loaded stem + .z80, else cwd snapshot.z80 */
pub fn run_tty(rom: &[u8], graphics: bool) -> Result<(), String>; /* terminal session; --graphics -> spectrum_kitty_frame/spectrum_sixel_frame, else block_grid redraw */
pub fn run_tty_tape(rom: &[u8], tape: &Path, graphics: bool) -> Result<(), String>; /* same session, tape fed as headless; snapshot path boots via load_snapshot */
pub fn autostart_events(load_frame: u64, run_frame: u64) -> Vec<KeyEvent>; /* LOAD "" then RUN, 10-frame cadence */
// i8080-cli lib (src/tape_tap.rs — .tap parsing, no machine)
pub struct TapReader<'a>; /* Iterator<Item = Result<TapBlock<'a>, TapError>>; next_raw() = verbatim flag+data+parity body */
pub struct TapBlock<'a> { pub flag: BlockFlag, pub data: &'a [u8] } /* flag 0x00 header / 0xFF data, checksum stripped */
pub fn parse_header(data: &[u8]) -> Result<TapHeader, TapError>; /* 17-byte header block */
// i8080-cli lib (src/tape_feed.rs — .tap as the EAR waveform)
pub struct BlockSpec { pub leader_edges: u64, pub sync_gap: u64 }
pub struct TapeFeed; /* (T-state, EAR level) edge timeline, anchored at a machine T-state */
impl TapeFeed { pub fn new(tap: &[u8], start: u64, leader_edges: u64, sync_gap: u64) -> Result<TapeFeed, TapError>;
    pub fn new_blocks(tap: &[u8], start: u64, specs: &[BlockSpec], block_hold: u64) -> Result<TapeFeed, TapError>;
    pub fn edges(&self) -> &[(u64, bool)]; pub fn end_time(&self) -> u64; pub fn sample(&self, t: u64) -> bool; pub fn ear_at(&mut self, t: u64) -> bool; }
pub fn split_tap(tap: &[u8], n: usize) -> Result<(Vec<u8>, Vec<u8>), TapError>; /* after first n blocks */
// i8080-cli lib (src/mkdisk.rs — CP/M goal phase M3; M4a adds the hard disk)
pub const IMAGE_SIZE: usize = 256_256; // 77 tracks x 26 sectors x 128 bytes
pub const HD_IMAGE_SIZE: usize = 4_177_920; // M4a: 255 tracks x 128 sectors x 128 bytes (z80pack-hd)
pub const HD_DIR_BLOCK_BYTES: usize; // M4a: the first data byte — the directory owns blocks 0..15 (32768)
pub fn build_image() -> Vec<u8>; /* the whole image in memory: system tracks (CCP E400h/BDOS EC00h/BIOS FA00h in wboot's load order), skewed directory at track 2 (nine tools from block 2, 0E5h empties; entry byte 13 = 0x80 pins the exact tool length — ED/LOAD/STAT/SUBMIT.COM end in a real 1Ah byte that `disk get` must not strip), tool data at their mapped blocks */
pub fn build_hd_image() -> Vec<u8>; /* M4a: the 4 MB z80pack-hd image — no system tracks, directory at block 0 (1024 entries x 32 bytes, linear: skew 0), the nine DRI tools as files from block 16, block b at byte 2048*b (DSM 2039 / DRM 1023, GOAL's facts) */
pub fn hd_system_bytes() -> Vec<u8>; /* M4c: the hard-disk system — CCP (E400h) + BDOS (EC00h) + cpm/HDBIOS.ASM (FA00h, the z80pack-hd geometry: identity sectran, no skew, alloc 0/1 FFh, chksiz 0, offset 0, 255-byte allocation vectors); the emulator loads it itself on cold and warm boot (7168 bytes fill E400h..FFFFh) */
pub fn mkdisk_file(path: &Path, force: bool) -> Result<(), String>; /* write it; an existing image without `force` is a one-line Err, never overwritten */
pub fn mkdisk_hd_file(path: &Path, force: bool) -> Result<(), String>; /* M4a: the same contract for the hard-disk image */
// i8080-cli lib (src/disk.rs — CP/M goal phase M5; M4a: both image kinds)
pub enum Kind { Floppy8, Hd4mb } /* M4a: the image kinds a disk command understands — known from the file size (GOAL) */
pub fn put_files(image: &Path, files: &[&Path]) -> Result<(), String>; /* store host files in the image of EITHER kind (Kind::of dispatches the geometry: the 8" directory at track 2 skewed / the hd directory at block 0 linear, data at the mapped blocks, the file's length pin in entry byte 13 — the ubytes field BDOS's search skips — len mod 128, or 0x80 for a whole number of records; bytes 14-15 stay real CP/M's; the last record tail-fills with 0x1A, CP/M's EOF character — a 0x00 tail is what HI-TECH's P1 rejects as "illegal character (00)" (M5a-6)); an existing name is replaced, its old blocks freed; one-line Err on every failure (including a wrong-size image), image untouched on failure */
pub fn get_file(image: &Path, file: &Path, out: Option<&Path>) -> Result<(), String>; /* extract the named file (case-insensitive) to `out` (the CLI's `-o out` or a positional path) or the normalized NAME.TYPE in the cwd, on either kind; the file's exact bytes when the entry pins the length (byte 13: 0x80 = whole records, 1..=127 = tail length — put_files/mkdisk), else record-aligned rc*128 with the trailing 1Ah run stripped (byte 13 = 0: a guest-written entry — ED's <ENDFILE> record padding — so the typed text comes back, GOAL 6); one-line Err on every failure, no output file written */
pub fn list_files(image: &Path) -> Result<Vec<String>, String>; /* list the image's directory files as NAME.TYPE, one per line in directory order, on either kind (multi-extent files once, as CP/M's DIR shows them); one-line Err on a missing/invalid image, never modified */
// i8080-cli lib (src/basic.rs — M2a)
pub const BBCBASIC: &[u8]; /* the unmodified 18944-byte BBCBASIC.COM, include_bytes! from the committed i8080-cli/bbc/BBCBASIC.COM (licence in LICENSES.md) */
pub fn machine(image: Option<&Path>) -> Result<BootMachine, String>; /* boot CP/M (the image, or a blank one in RAM) on the Z80 core, run the CCP's disk init (init_bdos_disk), load BBCBASIC at 0100h, enter it — no CP/M prompt first; `*BYE` (the DIST BYE entry, REBOOT = RST 0) ends the session: the warm boot raises `quit` and the emulator leaves back at the host shell (T4, GOAL outcome 2 as restored in 552d9cb — the embedded CP/M is an implementation detail, its `A>` never comes up) */
// i8080-cli lib (src/boot.rs — CP/M goal phase M4; M11 adds --cpu)
pub struct BootMachine { pub cpu: Cpu, pub bus: BootBus; /* + instruction budget */ }
impl BootMachine { pub fn new(image: &Path, second: Option<&Path>) -> Result<BootMachine, String>; /* = new_with_kind(.., CpuKind::I8080) */
    pub fn new_with_kind(image: &Path, second: Option<&Path>, kind: CpuKind) -> Result<BootMachine, String>; /* M11: `boot --cpu 8080|z80` — opens the image(s), cold-boot loads the 50 system sectors skewed into E400h, JMP FA00h at 0, on the selected core (the Z80 core runs the 8080 system unchanged) */
    pub fn new_mem(kind: CpuKind) -> Result<BootMachine, String>; /* M2a: a blank CP/M system image in RAM (mkdisk's layout; sector writes stay in RAM — saved programs are lost on exit), cold-booted, on the selected core — the `basic` machine without an image */
    pub fn load_com(&mut self, code: &[u8]) -> Result<(), String>; /* M2a: load a .COM at 0100h the way the CCP does; a program that does not fit the TPA is a one-line Err, never a panic */
    pub fn enter_program(&mut self); /* M2a: start the CPU at the loaded program's 0100h (the JMP FA00h vector at 0 stays for the warm boot the program's exit jumps to) */
    pub fn init_bdos_disk(&mut self) -> Result<(), String>; /* M3a: run BDOS fn 13 (reset disk system — the CCP init's call, OS2CCP.ASM) from a trampoline at 0100h before load_com: fills the per-disk state (DPH pointers, the DPB copy sectpt..offset, the allocation vector) a directly-entered program's BDOS ops need; hands back SP=0 and zeroed A–L (the reset state; fn 13's epilogue leaves C=0FFh/E=03Fh and BBC's entry misbehaves on them); one-line Err if it does not return */
    pub fn step(&mut self) -> Result<(), String>; /* one instruction; Err at the budget; while `bus.editing`, a CONIN that hit the open bus rolls back (the guest blocks and re-executes it — console idle never ends an edited line); on the `basic` machine (`bus.wboot_exit`, T4) a genuine warm boot ends the session instead — `quit` raised, no system reload, the tty loop exits clean / run_headless Ok; on the hard disk the warm boot restores the system the emulator loaded itself — at pc==0 while the 0-vector is live (FA00h cold, FA03h `wboote` after the guest rewrites it) and at pc==FA03 entered directly ($EXEC's doexit) (M5a-6) */ pub fn note_activity(&mut self); /* tty session: input resets the budget */ }
pub struct BootBus { /* 64K memory, the disk image(s) behind the port protocol, console queue, headless keys schedule */ pub blocked: bool, pub quit: bool, pub editing: bool, pub wboot_exit: bool /* T4: a genuine warm boot ends the session instead of reloading the system — set by the `basic` machine (`*BYE` leaves back at the host shell, GOAL outcome 2 restored); false on `boot`, whose ^C warm boot still reloads to a second `A>` (cpm04) */ } /* impl Bus; `editing`: a Backspace (08h) was pushed since the last line-ending key (<cr>/<lf>/^Z/^C) — push_input tracks it */ /* the open bus never ends a fn-10 line — real CP/M's line ends only on <cr> (T3: ending it on idle ran every key typed with a pause as its own command). One exception, host-side: the line AFTER an ^Z-ended one (`zf_arm`, armed by the ^Z byte, disarmed by a line-ending key or by the flush) flushes on the first console idle with buffered chars — the bus answers the <cr> the user's Enter would have sent, so ED's bare `E` saves and exits (GOAL 6) while the guest still ends its line only on a real CR */
pub type Key = (u64, Vec<u8>); /* GOAL outcome 7: delay-ms + bytes */
pub fn parse_keys_file(path: &Path) -> Result<Vec<Key>, String>; /* one event per line: '<delay> <text>', empty text = Enter, ^C/^Z/^] = control keys */
pub fn run_headless(m: &mut BootMachine, until: Option<&str>, keys: &[Key], sink: &mut impl Write) -> Result<(), String>; /* step, print every console byte to sink (sink write errors ignored by design — the cpm path's rule: a closed stdout, `grep -q` exiting on the sign-on, is the shell's problem, the guest session and its disk work are the product); Some(until): stop when it appears in the output produced AFTER the keys are exhausted (the last Enter is consumed when the command line ends — matching an earlier prompt would end the session before the command runs), Err when the console blocks or the budget ends; a warm boot on a `wboot_exit` machine ends the run Ok first (T4); None (fixb): play the whole keys file and end Ok when the guest blocks on console input with nothing left AND has been idle at its prompt for a sustained stretch (IDLE_STRETCH consecutive console-idle polls with no output, disk or input between — M2: two idles fire mid-output, cutting *BYE off before it ran) */
/* the guest BIOS (cpm/BIOS.ASM's pc* equates) reaches the host through these ports only —
   the whole cross-module surface: in 1 console char (0FFh open bus when none is buffered —
   BDOS readn0 checks it before the parity mask and keeps waiting for the line's <cr> —
   idle never ends a fn-10 line, T3; the session withholds it entirely while `editing` —
   step rolls the CONIN back), in 3 console status (0FFh ready, 0 none — ready only for already-fed
   input, so a scheduled-but-unfed key never shows up in CP/M's break poll; the M2a `basic`
   machine sets `feed_on_status`, whose status-polling guest (BBC BASIC's INKEY, BDOS fn 6)
   gets the schedule fed here too),
   in 8 disk data byte, in 9 disk status (0 ok); out 1 console char, out 4 drive, out 5 track,
   out 6 sector (1-based), out 7 command (0 read, 1 write), out 8 disk data byte. The emulator
   latches (drive, track, sector) from the OUTs and serves the image at (track*sectors+sector-1)*128
   (26 for the 8" kind, 128 for the hard-disk kind — M4c); a sector write hits the file at once.
   in 10 (0Ah) the geometry of the latched drive — 0 = 8" image, 1 = hard-disk image, 0FFh = no
   disk there: the hard-disk BIOS's seldsk (cpm/HDBIOS.ASM) asks it and picks the drive's disk
   parameter header (both kinds live in that BIOS, so A: may be the hard disk and B: either);
   the 8" BIOS never reads it. */
/* M12 headless proof (GOAL success 7): run `frames` machine frames, queueing the port-1
   pulses from keys.txt ("<frame> <key> <press|release>" per line; press queues the pulse,
   release ends the one-shot tap), then write the final 224x256 grayscale PNG — each braille
   cell becomes its 2x4 dots (bit i = dot i+1), read back by checks/png.py, never project code */
```
## Dependency direction
`i8080-cli` → `i8080-core` and `i8080-cli` → `i8080-asm` (build.rs and mkdisk). Core and asm never depend on the CLI or on each other; core logic never touches a terminal.
## Tests, checks, reference data
Unit tests in each crate; integration tests in `i8080-cli/tests` (CP/M verdicts + counts, assembler byte-match vs TST8080.PRN, headless screenshots) and `i8080-asm/tests` (`cpm02.rs`: the DR syntax rules + DUMP.ASM's verified 275-byte prefix vs DUMP.COM). The four .COM plus .ASM/.PRN/.MAC are not committed: fetched from altairclone.com into gitignored `fixtures/` (CI downloads them); expected verdicts live in GOAL.md. `verify.sh` is the local gate (fmt/build/clippy/test); `.github/workflows/` adds CI + v* release. Game source: `games/*.asm`; built `.bin` never committed.
