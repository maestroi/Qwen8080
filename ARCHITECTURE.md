# ARCHITECTURE
Status: M1 done (workspace stands up, `./verify.sh` green); M2 in progress — `Cpu::step` executes the MVI/LXI/CALL families, `CpmBus` carries the 64K CP/M memory and `run_cpm` runs a loaded program through BDOS fn 0/2/9. The structure below is real; internals fill in milestone by milestone (more opcode families M3+, assembler M7, machine M10, CLI subcommands M3/M7/M9-M12).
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
impl Cpu { pub fn new() -> Cpu; pub fn reset(&mut self); pub fn step<B: Bus>(&mut self, bus: &mut B) -> u8; /* cycles used */ pub fn pc(&self) -> u16; /* + sp, a, b..l read accessors */ }
pub struct CpmBus { /* 64K memory, program at 0100h */ pub out: Vec<u8>, pub halted: bool } // impl Bus; pub fn load(&mut self, code: &[u8]); BDOS fn 2/9 print; fn 0 or PC==0 halts
pub fn run_cpm(cpu: &mut Cpu, bus: &mut CpmBus) -> u64; // start at 0100h, step, intercept CALL 5 (BDOS), return cycles
pub struct SiBus { /* video RAM 2400–3FFF, IRQ line counter, port 1/2 inputs, shift register */ } // impl Bus
// i8080-asm
pub struct AsmError { pub line: usize, pub msg: String }
pub fn assemble(source: &str, org: u16) -> Result<Vec<u8>, AsmError>;
```
## Dependency direction
`i8080-cli` → `i8080-core` and `i8080-cli` → `i8080-asm` (build.rs only). Core and asm never depend on the CLI or on each other; core logic never touches a terminal.
## Tests, checks, reference data
Unit tests in each crate; integration tests in `i8080-cli/tests` (CP/M verdicts + counts, assembler byte-match vs TST8080.PRN, headless screenshots). The four .COM plus .ASM/.PRN/.MAC are not committed: fetched from altairclone.com into gitignored `fixtures/` (CI downloads them); expected verdicts live in GOAL.md. `verify.sh` is the local gate (fmt/build/clippy/test); `.github/workflows/` adds CI + v* release. Game source: `games/*.asm`; built `.bin` never committed.
