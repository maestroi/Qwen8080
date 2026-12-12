//! i8080-core: the Intel 8080 CPU and the machine buses. No I/O, no CLI.
//!
//! M1 stands up the skeleton: the `Bus` trait, the `Cpu` state and the two
//! bus types exist. Instruction execution (M2), BDOS (M2) and the Space
//! Invaders machine (M10) fill them in.

/// A memory-mapped bus the CPU reads from and writes to.
pub trait Bus {
    fn read(&mut self, addr: u16) -> u8;
    fn write(&mut self, addr: u16, v: u8);
}

/// Intel 8080 CPU state: pc, sp, the accumulator/BCDEHL, and the flags.
#[derive(Default)]
pub struct Cpu {
    pc: u16,
    sp: u16,
    a: u8,
    b: u8,
    c: u8,
    d: u8,
    e: u8,
    h: u8,
    l: u8,
    // Flags (S, Z, AC, P, CY) land with the instruction set in M2.
}

impl Cpu {
    /// A fresh CPU, as after reset: everything zero, pc at 0000h.
    pub fn new() -> Cpu {
        Cpu::default()
    }

    /// Reset the CPU to its power-on state.
    pub fn reset(&mut self) {
        *self = Cpu::default();
    }

    pub fn pc(&self) -> u16 {
        self.pc
    }
    pub fn sp(&self) -> u16 {
        self.sp
    }
    pub fn a(&self) -> u8 {
        self.a
    }
    pub fn b(&self) -> u8 {
        self.b
    }
    pub fn c(&self) -> u8 {
        self.c
    }
    pub fn d(&self) -> u8 {
        self.d
    }
    pub fn e(&self) -> u8 {
        self.e
    }
    pub fn h(&self) -> u8 {
        self.h
    }
    pub fn l(&self) -> u8 {
        self.l
    }

    /// Execute one instruction; returns the cycles it used.
    pub fn step<B: Bus>(&mut self, _bus: &mut B) -> u8 {
        unimplemented!("the instruction set lands in M2")
    }
}

/// CP/M BDOS bus: `CALL 5` with fn 2/9 prints, fn 0 or a jump to 0000h halts.
/// Execution lands in M2.
#[derive(Default)]
pub struct CpmBus {
    /// Everything BDOS printed, in order.
    pub out: Vec<u8>,
    /// Set when the program finishes (fn 0 or PC == 0).
    pub halted: bool,
}

/// Space Invaders hardware bus: video RAM 2400-3FFF, work RAM mirrored from
/// 4000, two IRQs, input ports, shift register. Lands in M10.
pub struct SiBus;
