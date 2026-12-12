//! i8080-core: the Intel 8080 CPU and the machine buses. No I/O, no CLI.
//!
//! M1 stood up the skeleton: the `Bus` trait, the `Cpu` state and the two
//! bus types. M2 adds execution: `CpmBus` carries the 64K CP/M memory (a
//! .COM loads at 0100h), `run_cpm` steps the CPU while intercepting
//! `CALL 5` (BDOS fn 0/2/9), and `Cpu::step` executes the instruction
//! families a small BDOS-print program needs. The Space Invaders machine
//! lands in M10.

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
    // Flags (S, Z, AC, P, CY) land with the arithmetic/logic instructions
    // (M3+); none of the M2 instruction families touches them.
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

    /// Execute one instruction; returns the cycles it used (per the Intel
    /// 8080 instruction-set summary). M2 covers the families a small
    /// BDOS-print program needs: MVI (00ddd110), LXI (00rp0001) and CALL
    /// (11001101). None of them touches the flags. More families land with
    /// the real test programs (M3+).
    pub fn step<B: Bus>(&mut self, bus: &mut B) -> u8 {
        let op = bus.read(self.pc);
        let op_addr = self.pc;
        self.pc = self.pc.wrapping_add(1);
        match op {
            // MVI r,data (00ddd110): the immediate byte into a register.
            0x06 | 0x0E | 0x16 | 0x1E | 0x26 | 0x2E | 0x3E => {
                let data = bus.read(self.pc);
                self.pc = self.pc.wrapping_add(1);
                match op {
                    0x06 => self.b = data,
                    0x0E => self.c = data,
                    0x16 => self.d = data,
                    0x1E => self.e = data,
                    0x26 => self.h = data,
                    0x2E => self.l = data,
                    _ => self.a = data, // 0x3E
                }
                7
            }
            // MVI M,data (00110110): the immediate byte into (HL).
            0x36 => {
                let data = bus.read(self.pc);
                self.pc = self.pc.wrapping_add(1);
                bus.write(((self.h as u16) << 8) | self.l as u16, data);
                10
            }
            // LXI rp,data (00rp0001): 16-bit immediate, low byte first.
            0x01 | 0x11 | 0x21 | 0x31 => {
                let lo = bus.read(self.pc);
                let hi = bus.read(self.pc.wrapping_add(1));
                self.pc = self.pc.wrapping_add(2);
                match op & 0x30 {
                    0x00 => {
                        self.b = hi;
                        self.c = lo;
                    } // LXI B
                    0x10 => {
                        self.d = hi;
                        self.e = lo;
                    } // LXI D
                    0x20 => {
                        self.h = hi;
                        self.l = lo;
                    } // LXI H
                    _ => self.sp = ((hi as u16) << 8) | lo as u16, // LXI SP
                }
                10
            }
            // CALL addr (11001101): push the return address, then jump.
            0xCD => {
                let lo = bus.read(self.pc);
                let hi = bus.read(self.pc.wrapping_add(1));
                self.pc = self.pc.wrapping_add(2);
                let target = ((hi as u16) << 8) | lo as u16;
                self.sp = self.sp.wrapping_sub(1);
                bus.write(self.sp, (self.pc >> 8) as u8);
                self.sp = self.sp.wrapping_sub(1);
                bus.write(self.sp, (self.pc & 0xFF) as u8);
                self.pc = target;
                17
            }
            _ => unimplemented!("opcode {:#04x} at {:#06x}", op, op_addr),
        }
    }
}

/// CP/M BDOS bus: the 64K memory a .COM program runs in (loaded at 0100h),
/// `CALL 5` with fn 2/9 printing into `out`, fn 0 or a jump to 0000h halting.
pub struct CpmBus {
    mem: Vec<u8>,
    /// Everything BDOS printed, in order.
    pub out: Vec<u8>,
    /// Set when the program finishes (fn 0 or PC == 0).
    pub halted: bool,
}

impl Default for CpmBus {
    fn default() -> CpmBus {
        CpmBus {
            mem: vec![0; 0x10000],
            out: Vec::new(),
            halted: false,
        }
    }
}

impl CpmBus {
    /// Load a .COM-style program at 0100h, CP/M's load address.
    pub fn load(&mut self, code: &[u8]) {
        assert!(
            0x0100 + code.len() <= self.mem.len(),
            "program overflows the 64K memory"
        );
        self.mem[0x0100..0x0100 + code.len()].copy_from_slice(code);
    }
}

impl Bus for CpmBus {
    fn read(&mut self, addr: u16) -> u8 {
        self.mem[addr as usize]
    }
    fn write(&mut self, addr: u16, v: u8) {
        self.mem[addr as usize] = v;
    }
}

/// Run a CP/M program on `bus` until it halts: start the CPU at CP/M's
/// entry point 0100h, step, intercept `CALL 5` at pc 0005h — BDOS fn 0
/// halts, fn 2 prints the character in E, fn 9 prints the `$`-terminated
/// string at DE — then return to the address the CALL pushed. Returns the
/// total cycles executed.
pub fn run_cpm(cpu: &mut Cpu, bus: &mut CpmBus) -> u64 {
    cpu.pc = 0x0100; // CP/M loads a .COM at 0100h and starts there (GOAL.md)
    let mut cycles = 0u64;
    while !bus.halted {
        if cpu.pc == 0x0000 {
            bus.halted = true;
            break;
        }
        if cpu.pc == 0x0005 {
            // BDOS dispatch (the return address is on the stack).
            match cpu.c {
                0 => {
                    bus.halted = true;
                    break;
                }
                2 => bus.out.push(cpu.e),
                9 => {
                    let mut addr = ((cpu.d as u16) << 8) | cpu.e as u16;
                    loop {
                        let ch = bus.read(addr);
                        if ch == b'$' {
                            break;
                        }
                        bus.out.push(ch);
                        addr = addr.wrapping_add(1);
                    }
                }
                _ => {} // unsupported fn: ignored, like a no-op BDOS call
            }
            // Return to the caller: pop what the CALL pushed.
            let lo = bus.read(cpu.sp);
            let hi = bus.read(cpu.sp.wrapping_add(1));
            cpu.pc = ((hi as u16) << 8) | lo as u16;
            cpu.sp = cpu.sp.wrapping_add(2);
            continue;
        }
        cycles += u64::from(cpu.step(bus));
    }
    cycles
}

/// Space Invaders hardware bus: video RAM 2400-3FFF, work RAM mirrored from
/// 4000, two IRQs, input ports, shift register. Lands in M10.
pub struct SiBus;
