# ARCHITECTURE.md — planned structure (repo is brief-only; no code exists yet)

## Crates (cargo workspace, per GOAL.md)
- i8080-core: 8080 CPU (opcodes/flags/cycle counts) + Space Invaders machine (memory map, ports, interrupts, shift register). No I/O, no deps.
- i8080-asm: two-pass assembler for Intel-syntax 8080 source (ORG/EQU/DB/DW/DS/labels) → byte image. Standalone.
- i8080-cli: bin `i8080`: cpm mode (BDOS 0/2/9 via CALL 5), asm mode, TUI list+player, headless mode (keys.txt, PNG), braille renderer. Only crossterm user.

## Interfaces
```rust
// i8080-core
pub trait Bus { fn read(&mut self, addr: u16) -> u8; fn write(&mut self, addr: u16, v: u8); }
pub struct Machine;   // CPU + SI hardware; implements Bus
impl Machine {
    pub fn space_invaders() -> Self;
    pub fn step(&mut self) -> u16;                    // one insn, returns cycles
    pub fn run_frame(&mut self, keys: &Keys) -> u16;  // cycles to next interrupt
}
pub struct Keys { pub coin: bool, pub p1: bool, pub p2: bool, pub fire: bool, pub left: bool, pub right: bool }
// i8080-asm
pub fn assemble(src: &str) -> Result<Vec<u8>, AsmError>; // image starting at ORG
pub struct AsmError { pub line: usize, pub msg: String }
```

## Dependencies
i8080-cli → i8080-core, i8080-asm. core and asm depend on nothing else in the workspace; core never depends on any frontend (cli is a thin shell over core/asm).

## Tests, checks, reference data
- Unit tests colocated per module; integration tests in i8080-cli/tests/ (CPU vectors, assembler golden bytes vs TST8080, headless determinism/pixel-diff).
- Test .COM files + TST8080.ASM/.PRN: never committed; CI/fixture script fetches them from the REFERENCES.md URLs into a gitignored dir. games/<name>.asm lives in the repo; game .bin never committed.
- Gate: verify.sh (fmt → clippy → test → build) mirrors CI; CI additionally downloads and runs the four test programs.
