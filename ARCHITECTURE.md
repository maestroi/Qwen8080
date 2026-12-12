# ARCHITECTURE
Status: M1–M6 done (workspace stands up, `./verify.sh` green; `./checks/m03.sh`–`./checks/m06.sh` PASS). `Cpu::step` now executes the full 8080 instruction set TST8080 exercises — data transfer, arithmetic/logic with the S/Z/AC/P/CY flags, INR/DCR/INX/DCX/DAD, DAA/rotates, branches/calls/returns, stack (PUSH/POP/XTHL/SPHL/PCHL/XCHG) — and never panics on an undefined opcode; `CpmBus` carries the 64K CP/M memory, `run_cpm` runs a loaded program through BDOS fn 0/2/9, and the `i8080 cpm` subcommand loads a .COM at 0100h, runs it and prints BDOS output ended on a line boundary — one newline appended when the program's last console byte is not one, never for a silent run (one-line error + exit 1 on a file that is not a .COM program — missing, unreadable, empty, oversized, or an extension other than .COM; a valid silent .COM keeps a one-line no-output note + exit 0). M6 added the instruction/cycle counters (`Cpu::instructions`/`Cpu::cycles`, bumped by every `step` and by the runner's emulated events) that let `i8080-cli/tests/m6_counts.rs` assert GOAL.md's exact counts (TST8080 651/4924, 8080PRE 1061/7817), and fixed the one cycle value that differed from the reference tables (R cc not-taken: 5, pastraiser's 8080 opcode table). The structure below is real; internals fill in milestone by milestone (assembler M7, machine M10, remaining CLI subcommands M7/M9-M12).
## Crates (cargo workspace, per GOAL.md Constraints)
- `i8080-core` — 8080 CPU (all opcodes, flags S/Z/AC/P/CY, cycle counts) plus two machine buses: CP/M BDOS (CALL 5, fn 0/2/9) and Space Invaders hardware (ROM/RAM/video map, two IRQs, input ports, shift register). No I/O, no CLI.
- `i8080-asm` — two-pass assembler: Intel mnemonics, ORG/EQU/DB/DW/DS, labels, `;` comments, `0FFH` numbers; errors name line and problem.
- `i8080-cli` — the `i8080` binary: `cpm` runner, `asm`, bare TUI game list, `play` (interactive + `--headless --frames --screenshot --keys`), braille renderer, terminal setup/teardown.
- `games/` — game `.asm` sources committed; `i8080-cli`'s build.rs assembles them with `i8080-asm` into OUT_DIR; `.bin` never committed.
## Interfaces (the only cross-crate surface)
```rust
// i8080-core
pub trait Bus { fn read(&mut self, addr: u16) -> u8; fn write(&mut self, addr: u16, v: u8); }
pub struct Cpu { /* pc, sp, a, b..h, flags, instruction+cycle counters */ }
impl Cpu { pub fn new() -> Cpu; pub fn reset(&mut self); pub fn step<B: Bus>(&mut self, bus: &mut B) -> u8; /* cycles used; bumps both counters */ pub fn pc(&self) -> u16; /* + sp, a, b..l read accessors */ pub fn instructions(&self) -> u64; pub fn cycles(&self) -> u64; /* since creation/reset */ }
pub struct CpmBus { /* 64K memory, program at 0100h */ pub out: Vec<u8>, pub halted: bool } // impl Bus; pub fn load(&mut self, code: &[u8]); BDOS fn 2/9 print (NUL never recorded — the console is terminal-like); fn 0 or PC==0 halts
pub fn run_cpm(cpu: &mut Cpu, bus: &mut CpmBus) -> u64; // start at 0100h, step, intercept CALL 5 (BDOS), return cycles == cpu.cycles(); each intercepted trap counts 2 instructions/20 cycles and a 0000h halt 1/10 (the superzazu accounting GOAL.md's exact counts come from)
pub struct SiBus { /* video RAM 2400–3FFF, IRQ line counter, port 1/2 inputs, shift register */ } // impl Bus
// i8080-asm
pub struct AsmError { pub line: usize, pub msg: String }
pub fn assemble(source: &str, org: u16) -> Result<Vec<u8>, AsmError>;
```
## Dependency direction
`i8080-cli` → `i8080-core` and `i8080-cli` → `i8080-asm` (build.rs only). Core and asm never depend on the CLI or on each other; core logic never touches a terminal.
## Tests, checks, reference data
Unit tests in each crate; integration tests in `i8080-cli/tests` (CP/M verdicts + counts, assembler byte-match vs TST8080.PRN, headless screenshots). The four .COM plus .ASM/.PRN/.MAC are not committed: fetched from altairclone.com into gitignored `fixtures/` (CI downloads them); expected verdicts live in GOAL.md. `verify.sh` is the local gate (fmt/build/clippy/test); `.github/workflows/` adds CI + v* release. Game source: `games/*.asm`; built `.bin` never committed.
