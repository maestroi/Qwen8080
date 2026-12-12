# ARCHITECTURE — i8080 (2026-12-12: repo is docs only — no code exists yet, so nothing existing to change)

Cargo workspace. Dependency direction only: i8080-cli → {i8080-core, i8080-asm}; core and asm are
pure libraries (no I/O, no terminal code) and never depend on the CLI or on each other.

- i8080-core — the 8080 CPU and the Space Invaders machine: 0000–3FFF map, 1bpp video RAM, ports 1–6,
  shift register, 2 IRQs per frame, ~33k cycles/frame at 1.9968 MHz.
- i8080-asm — assembler for Intel-syntax 8080 source (ORG, EQU, DB, DW, DS, labels, `;` comments);
  emits the byte image, or an error naming file + line + reason.
- i8080-cli — the `i8080` binary and all frontends: `cpm FILE` (.COM at 0100h, BDOS 0/2/9),
  `asm SRC -o OUT`; no args → TUI menu over games/*.bin; `play [--headless --frames N --screenshot P --keys K]`.

Interfaces — the only things crossing crate boundaries:
```rust
// i8080-core (no I/O)
pub trait Bus { fn read(&mut self, a: u16) -> u8; fn write(&mut self, a: u16, v: u8); }
pub struct Cpu;
impl Cpu { pub fn reset(&mut self); pub fn step(&mut self, bus: &mut dyn Bus) -> u8 /* T-cycles */; }
pub struct Invaders; // impl Bus: memory, video frame buffer, port state, IRQ scheduler
// i8080-asm
pub struct AsmError { pub line: usize, pub msg: String }
pub fn assemble(src: &str) -> Result<Vec<u8>, AsmError>; // image starting at the lowest ORG
// i8080-cli (leaf; nothing depends on it)
pub fn run_cpm(prog: &[u8], out: &mut dyn Write) -> Result<Stats, CpmError>; // loads .COM, runs BDOS
pub fn main(); // dispatch; cpm/asm failures = one-line error + exit 1, never a panic
```

Tests/checks/data: unit tests live in each crate (`tests/`); CP/M fixtures (4 .COM + TST8080.ASM) in gitignored
`fixtures/` fetched by verify.sh; game source `games/*.asm` built by i8080-asm (binaries never committed);
`verify.sh` = local gate (fmt/clippy/build/test + release CPU tests + assembler byte-compare), CI + v* releases mirror it; ground truth in GOAL.md/REFERENCES.md/LICENSES.md.