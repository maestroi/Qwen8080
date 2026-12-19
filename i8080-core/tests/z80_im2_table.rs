//! M4c-3 — the Castaway loader-death cause: IM 2 must CALL to the word
//! stored in the vector table, not to the table address itself. UM0080 (the
//! Z80 documented manual, `.git/openloop-ref/z80-documented.pdf`, "Interrupt
//! Mode 2"): "A call is made to the address read from memory. What address is
//! read from is calculated as follows: (I register) × 256 + (value on bus).
//! ... Of course a word (two bytes) are read, making the address where the
//! call is made to. In this way, you can have a vector table for interrupts."
//!
//! The vector byte indexes a 256-byte table at `(I << 8)`; the 16-bit little-
//! endian word stored at that address is the new PC. This is exactly what lets
//! a game fill a page with a repeated byte and still land on its handler — the
//! Castaway loader fills `D000h-D101h` with `0D1h` and puts `JP _isr` at
//! `D1D1h`, so any floating-bus vector reads the word `D1D1h` and calls it.
//! Without the word-fetch the ack lands on the table address and executes the
//! filler bytes as code (the `POP DE`/NOP sled that derails the loader).
//! Ground truth: UM0080's interrupt chapter — seen red on the pre-fix core
//! (ack set `pc = (I << 8) | vector`), green with the word-fetch.

use i8080_core::{Bus, Cpu, CpuKind};

/// A 64K RAM bus (no ports — the vector rides `request_irq` directly).
struct Ram(Vec<u8>);

impl Ram {
    fn load(&mut self, addr: u16, bytes: &[u8]) {
        for (i, b) in bytes.iter().enumerate() {
            self.0[(addr + i as u16) as usize] = *b;
        }
    }
}

impl Bus for Ram {
    fn read(&mut self, addr: u16) -> u8 {
        self.0[addr as usize]
    }
    fn write(&mut self, addr: u16, v: u8) {
        self.0[addr as usize] = v;
    }
}

/// `code` at 0000h on a fresh Z80 (pc 0000h, sp 0000h, IFF1 off), stepped
/// `n` times.
fn run(code: &[u8], n: usize) -> (Cpu, Ram) {
    let mut ram = Ram(vec![0; 65536]);
    ram.load(0, code);
    let mut cpu = Cpu::with_kind(CpuKind::Z80);
    for _ in 0..n {
        cpu.step(&mut ram);
    }
    (cpu, ram)
}

#[test]
fn im2_calls_to_the_word_stored_in_the_vector_table() {
    // LXI SP,0FF00h; MVI A,0D0h; LD I,A; IM 2; EI; NOP — six steps, pc 000Bh.
    let code = [
        0x31, 0x00, 0xFF, 0x3E, 0xD0, 0xED, 0x47, 0xED, 0x5E, 0xFB, 0x00,
    ];
    let (mut cpu, mut ram) = run(&code, 6);
    assert_eq!(cpu.i(), 0xD0, "LD I,A stored");
    assert_eq!(cpu.im(), 2);
    // The table entry at (I << 8) | 0xFF = 0D0FFh holds the handler 1234h.
    ram.load(0xD0FF, &[0x34, 0x12]);
    cpu.request_irq(0xFF);
    assert!(cpu.service_irq(&mut ram), "IM 2 interrupt must be accepted");
    assert_eq!(
        cpu.pc(),
        0x1234,
        "IM 2 calls to the word read from (I << 8) | vector (UM0080), not to \
         the address itself"
    );
    // The interrupted PC (000Bh) is pushed low-then-high; IFF1 clears.
    assert_eq!(ram.read(0xFEFE), 0x0B, "return address pushed, low byte");
    assert_eq!(ram.read(0xFEFF), 0x00, "return address pushed, high byte");
    assert!(!cpu.int_enabled(), "acceptance clears IFF1");
}

#[test]
fn im2_word_fetch_follows_the_vector_across_the_page() {
    // Same setup with I = 0x40 and vector 0x00: the table entry at 4000h is
    // the target, proving the fetch follows (I << 8) | vector, not a fixed
    // slot. A pre-fix core would land on 4000h itself.
    let code = [
        0x31, 0x00, 0xFF, 0x3E, 0x40, 0xED, 0x47, 0xED, 0x5E, 0xFB, 0x00,
    ];
    let (mut cpu, mut ram) = run(&code, 6);
    assert_eq!(cpu.i(), 0x40);
    assert_eq!(cpu.im(), 2);
    ram.load(0x4000, &[0xCD, 0xAB]); // word ABCDh
    cpu.request_irq(0x00);
    assert!(cpu.service_irq(&mut ram));
    assert_eq!(cpu.pc(), 0xABCD, "the word at (I << 8) | 00h is the target");
}
