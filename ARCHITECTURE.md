# ARCHITECTURE
Status: M1–M9 done; M10 in progress. `./verify.sh` green through M9; the M10 machine (SiBus memory map/ports/shift register/IRQs, CPU DI/EI + interrupt ack, `Machine`/`render_grid` in the new i8080-cli lib target) lands with this increment, plus the `play`/TUI wire-up in main.rs. `Cpu::step` executes the full 8080 instruction set TST8080 exercises — data transfer, arithmetic/logic with the S/Z/AC/P/CY flags, INR/DCR/INX/DCX/DAD, DAA/rotates, branches/calls/returns, stack (PUSH/POP/XTHL/SPHL/PCHL/XCHG) — and never panics on an undefined opcode; `CpmBus` carries the 64K CP/M memory, `run_cpm` runs a loaded program through BDOS fn 0/2/9, and the `i8080 cpm` subcommand loads a .COM at 0100h, runs it and prints BDOS output ended on a line boundary — one newline appended when the program's last console byte is not one, never for a silent run (one-line error + exit 1 on a file that is not a .COM program — missing, unreadable, empty, oversized, or an extension other than .COM; a valid silent .COM keeps a one-line no-output note + exit 0). M6 added the instruction/cycle counters (`Cpu::instructions`/`Cpu::cycles`, bumped by every `step` and by the runner's emulated events) that let `i8080-cli/tests/m6_counts.rs` assert GOAL.md's exact counts (TST8080 651/4924, 8080PRE 1061/7817), and fixed the one cycle value that differed from the reference tables (R cc not-taken: 5, pastraiser's 8080 opcode table). M7 added the two-pass assembler; M9 the game source + build.rs. The CP/M goal phase (new-plan milestones, CHECKS.md note) adds `mkdisk` at its M3: the `cpm/` system sources + tools below, the `i8080-cli` `mkdisk` subcommand, and the assembler extensions needed to build DRI's OS2CCP/OS3BDOS (SET, DS word/byte, TDOLL `$`-stripping, reserved register symbols, expression register operands). The structure below is real; internals fill in milestone by milestone (remaining CLI subcommands M10–M12).
## Crates (cargo workspace, per GOAL.md Constraints)
- `i8080-core` — 8080 CPU (all opcodes, flags S/Z/AC/P/CY, cycle counts) plus two machine buses: CP/M BDOS (CALL 5, fn 0/2/9) and Space Invaders hardware (ROM/RAM/video map, two IRQs, input ports, shift register). No I/O, no CLI.
- `i8080-asm` — two-pass assembler: Digital Research source as written (M2) — Intel mnemonics, ORG/EQU/DB/DW/DS/END/IF/ELSE/ENDIF/TITLE, labels (colon or bare, alone-on-a-line legal), `;` comments, `!` statement separators, DR operators NOT/AND/OR/SHL/SHR/MOD, `$` = location counter, `'A'` char literals, case-insensitive, source ends at the first Ctrl-Z; errors name line and problem. The CP/M goal phase's M3 extends it just enough to build DRI's system: `SET` (EQU-like, deferred when forward-referencing), `DS WORD`/`DS BYTE`, eager-then-deferred EQU evaluation, TDOLL `$`-stripping inside names/numbers (`bdos$inr` → `bdosinr`, labels too), reserved single-char register symbols A=7,B=0,C=1,D=2,E=3,H=4,L=5,M=6 (TV1/CHAR1 in AS4SEAR.ASM, verified against the shipped CPM.SYS), register operands evaluated as expressions (`mov arecl,m` with `arech equ b`), and 16-bit wrap for word operands.
- `i8080-cli` — the `i8080` binary plus a lib target (src/lib.rs) holding the testable core: `cpm` runner, `asm`, `mkdisk` (CP/M goal phase M3: src/mkdisk.rs builds the 256,256-byte system image and writes it, refusing to overwrite without `force`), `disk put` (CP/M goal phase M5: src/disk.rs stores host files in an image — directory entry + data at the mapped blocks, existing names replaced), `disk get` (CP/M goal phase M6: src/disk.rs extracts an image file back to the host — record-aligned rc*128 bytes, `-o` or the normalized NAME.TYPE in the cwd), `disk ls` (CP/M goal phase M8: src/disk.rs lists the image's directory files without booting), `boot` (CP/M goal phase M4: src/boot.rs runs the real CP/M 2.2 on a 64K BootBus behind the BIOS's `pc*` ports — terminal session with Ctrl-C warm boot / Ctrl-] quit, or the headless keys-file run; `--trace-keys` logs every incoming keyboard byte in hex on stderr — T2), bare TUI game list, `play` (interactive + `--headless --frames --screenshot --keys` from M12), the `Machine` frame driver and the braille renderer, terminal setup/teardown.
- `games/` — game `.asm` sources committed; `i8080-cli`'s build.rs assembles them with `i8080-asm` into OUT_DIR; `.bin` never committed.
- `cpm/` — the CP/M 2.2 system `mkdisk` writes (committed, LICENSES.md): DRI's OS2CCP.ASM (org E400h) with changed ORG only, and OS3BDOS.ASM (org EC00h — its `bios equ ($ and 0ff00h)+100h` then lands the BIOS at FA00h) with the ORG change plus two small fixes beyond it: `diocomp` sets dcnt=enddir (`call set$end$dir`, 3 bytes) on a disk error, so the failed read ends the directory scan and one operation prints one error — DRI's persub "ignore the error" continuation otherwise re-reads the same failing record forever: a drive with no disk (`B:` on a single-image boot) printed one `Bdos Err On B: Bad Sector` per directory entry, a flood Ctrl-C could not leave (fix item, ruling in NOTES.md); and fn 10's `readn0` ends the line on `ctlz` as well as CR/LF (`readzf` stores the char, then `readen`), so ED's documented `<ENDFILE>`-terminated commands work — a stray ^Z otherwise glued the next command onto its line, where ED's one-line error ate it (fix item, ruling in NOTES.md); CBIOS.ASM as the structural reference, this project's own BIOS.ASM (64K: 17 vectors at FA00h, the 8" skew/DPB tables, wboot's 44-sector load, and the console/disk I/O handlers talking to the emulator through the `pc*` ports — M4), and `tools/` with the nine DRI .COMs (PIP, ED, ASM, LOAD, STAT, DDT, DUMP, SUBMIT, XSUB) from cpm22-b.zip.
## Interfaces (the only cross-crate surface)
```rust
// i8080-core
pub trait Bus { fn read(&mut self, addr: u16) -> u8; fn write(&mut self, addr: u16, v: u8);
    fn in_port(&mut self, port: u8) -> u8;  /* default 0xFF — open bus */
    fn out_port(&mut self, port: u8, v: u8); /* default: ignored */ }
pub struct Cpu { /* pc, sp, a, b..h, flags, instruction+cycle counters, int_on/ei_pending */ }
impl Cpu { pub fn new() -> Cpu; pub fn reset(&mut self); pub fn step<B: Bus>(&mut self, bus: &mut B) -> u8; /* cycles used; bumps both counters */ pub fn pc(&self) -> u16; /* + sp, a, b..l read accessors */ pub fn instructions(&self) -> u64; pub fn cycles(&self) -> u64; /* since creation/reset */
    pub fn int_enabled(&self) -> bool; /* DI/EI flip-flop; power-on off */
    pub fn int_ack<B: Bus>(&mut self, bus: &mut B, target: u16); /* push pc, jump, RST-sized (11/1) */ }
pub struct CpmBus { /* 64K memory, program at 0100h */ pub out: Vec<u8>, pub halted: bool } // impl Bus; pub fn load(&mut self, code: &[u8]); BDOS fn 2/9 print (NUL never recorded — the console is terminal-like); fn 0 or PC==0 halts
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
// i8080-asm
pub struct AsmError { pub line: usize, pub msg: String }
pub fn assemble(source: &str, org: u16) -> Result<Vec<u8>, AsmError>;
// i8080-cli lib (src/lib.rs — the binary's testable core; M10)
pub const GRID_COLS: usize = 112; pub const GRID_ROWS: usize = 64; // braille 2x4 cells of the 224x256 picture
pub struct Machine { pub cpu: Cpu, pub bus: SiBus }
impl Machine { pub fn new(rom: &[u8]) -> Machine;
    pub fn run_budget(&mut self, cycles: u64); /* step until `cycles` consumed; serves IRQs when enabled */
    pub fn frame(&mut self); /* one video frame: run_budget(SI_FRAME_CYCLES) */ }
pub fn render_grid(bus: &SiBus) -> Vec<Vec<char>>; /* 64x112 braille; VRAM row 0 = grid bottom (byte 2400 lower-left, 3FFF upper-right), bit i = braille dot i+1 (U+2800 + byte) */
pub fn fit_grid(grid: &[Vec<char>], cols: u16, rows: u16) -> Vec<Vec<char>>; /* nearest-neighbour fit of the picture into a cols x (rows-1) area (the status line owns the last row); identity at 112x65, scales up on larger terminals, empty when there is no picture area */
pub fn run_headless(rom: &[u8], frames: u64, screenshot: &Path, keys: Option<&Path>) -> Result<(), String>;
// i8080-cli lib (src/mkdisk.rs — CP/M goal phase M3)
pub const IMAGE_SIZE: usize = 256_256; // 77 tracks x 26 sectors x 128 bytes
pub fn build_image() -> Vec<u8>; /* the whole image in memory: system tracks (CCP E400h/BDOS EC00h/BIOS FA00h in wboot's load order), skewed directory at track 2 (nine tools from block 2, 0E5h empties; entry byte 13 = 0x80 pins the exact tool length — ED/LOAD/STAT/SUBMIT.COM end in a real 1Ah byte that `disk get` must not strip), tool data at their mapped blocks */
pub fn mkdisk_file(path: &Path, force: bool) -> Result<(), String>; /* write it; an existing image without `force` is a one-line Err, never overwritten */
// i8080-cli lib (src/disk.rs — CP/M goal phase M5)
pub fn put_files(image: &Path, files: &[&Path]) -> Result<(), String>; /* store host files in the image (mkdisk's layout: directory entry at track 2 skewed, data at the mapped blocks, arecord = block*8 + (j%1024)/128, the file's length pin in entry byte 13 — the ubytes field BDOS's search skips — len mod 128, or 0x80 for a whole number of records, which with the record count pins the exact length; bytes 14-15 stay real CP/M's); an existing name is replaced, its old blocks freed; one-line Err on every failure, image untouched on failure */
// i8080-cli lib (src/disk.rs — CP/M goal phase M6)
pub fn get_file(image: &Path, file: &Path, out: Option<&Path>) -> Result<(), String>; /* extract the named file (case-insensitive) to `out` or the normalized NAME.TYPE in the cwd; the file's exact bytes when the entry pins the length (byte 13: 0x80 = whole records, 1..=127 = tail length — put_files/mkdisk), else record-aligned rc*128 with the trailing 1Ah run stripped (byte 13 = 0: a guest-written entry — ED's <ENDFILE> record padding — so the typed text comes back, GOAL 6); one-line Err on every failure, no output file written */
// i8080-cli lib (src/disk.rs — CP/M goal phase M8)
pub fn list_files(image: &Path) -> Result<Vec<String>, String>; /* list the image's directory files as NAME.TYPE, one per line in directory order (multi-extent files once, as CP/M's DIR shows them); one-line Err on a missing/invalid image, never modified */
// i8080-cli lib (src/boot.rs — CP/M goal phase M4)
pub struct BootMachine { pub cpu: Cpu, pub bus: BootBus; /* + instruction budget */ }
impl BootMachine { pub fn new(image: &Path, second: Option<&Path>) -> Result<BootMachine, String>; /* opens the image(s), cold-boot loads the 50 system sectors skewed into E400h, JMP FA00h at 0 */
    pub fn step(&mut self) -> Result<(), String>; /* one instruction; Err at the budget; while `bus.editing`, a CONIN that hit the open bus rolls back (the guest blocks and re-executes it — console idle never ends an edited line) */ pub fn note_activity(&mut self); /* tty session: input resets the budget */ }
pub struct BootBus { /* 64K memory, the disk image(s) behind the port protocol, console queue, headless keys schedule */ pub blocked: bool, pub quit: bool, pub editing: bool } /* impl Bus; `editing`: a Backspace (08h) was pushed since the last line-ending key (<cr>/<lf>/^Z/^C) — push_input tracks it */ /* the open bus never ends a fn-10 line — real CP/M's line ends only on <cr> (T3: ending it on idle ran every key typed with a pause as its own command). One exception, host-side: the line AFTER an ^Z-ended one (`zf_arm`, armed by the ^Z byte, disarmed by a line-ending key or by the flush) flushes on the first console idle with buffered chars — the bus answers the <cr> the user's Enter would have sent, so ED's bare `E` saves and exits (GOAL 6) while the guest still ends its line only on a real CR */
pub type Key = (u64, Vec<u8>); /* GOAL outcome 7: delay-ms + bytes */
pub fn parse_keys_file(path: &Path) -> Result<Vec<Key>, String>; /* one event per line: '<delay> <text>', empty text = Enter, ^C/^Z/^] = control keys */
pub fn run_headless(m: &mut BootMachine, until: Option<&str>, keys: &[Key], sink: &mut impl Write) -> Result<(), String>; /* step, print every console byte to sink; Some(until): stop when it appears in the output produced AFTER the keys are exhausted (the last Enter is consumed when the command line ends — matching an earlier prompt would end the session before the command runs), Err when the console blocks or the budget ends; None (fixb): play the whole keys file and end Ok when the guest blocks on console input with nothing left */
/* the guest BIOS (cpm/BIOS.ASM's pc* equates) reaches the host through these ports only —
   the whole cross-module surface: in 1 console char (0FFh open bus when none is buffered —
   BDOS readn0 checks it before the parity mask and keeps waiting for the line's <cr> —
   idle never ends a fn-10 line, T3; the session withholds it entirely while `editing` —
   step rolls the CONIN back), in 3 console status (0FFh ready, 0 none — ready only for already-fed
   input, so a scheduled-but-unfed key never shows up in CP/M's break poll),
   in 8 disk data byte, in 9 disk status (0 ok); out 1 console char, out 4 drive, out 5 track,
   out 6 sector (1-based), out 7 command (0 read, 1 write), out 8 disk data byte. The emulator
   latches (drive, track, sector) from the OUTs and serves the image at (track*26+sector-1)*128;
   a sector write hits the file at once. */
/* M12 headless proof (GOAL success 7): run `frames` machine frames, queueing the port-1
   pulses from keys.txt ("<frame> <key> <press|release>" per line; press queues the pulse,
   release ends the one-shot tap), then write the final 224x256 grayscale PNG — each braille
   cell becomes its 2x4 dots (bit i = dot i+1), read back by checks/png.py, never project code */
```
## Dependency direction
`i8080-cli` → `i8080-core` and `i8080-cli` → `i8080-asm` (build.rs and mkdisk). Core and asm never depend on the CLI or on each other; core logic never touches a terminal.
## Tests, checks, reference data
Unit tests in each crate; integration tests in `i8080-cli/tests` (CP/M verdicts + counts, assembler byte-match vs TST8080.PRN, headless screenshots) and `i8080-asm/tests` (`cpm02.rs`: the DR syntax rules + DUMP.ASM's verified 275-byte prefix vs DUMP.COM). The four .COM plus .ASM/.PRN/.MAC are not committed: fetched from altairclone.com into gitignored `fixtures/` (CI downloads them); expected verdicts live in GOAL.md. `verify.sh` is the local gate (fmt/build/clippy/test); `.github/workflows/` adds CI + v* release. Game source: `games/*.asm`; built `.bin` never committed.
