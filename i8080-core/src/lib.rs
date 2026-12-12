//! i8080-core — Intel 8080 CPU + Space Invaders machine. No I/O, no deps.
//!
//! Skeleton-1 scope: the minimal instruction subset our own program needs
//! (NOP, MVI, LXI, MOV, CALL, RET, HLT) plus the BDOS hook on `CALL 0005h`.
//! Opcodes, encodings and cycle counts follow the reference table
//! (.git/openloop-ref/8080a-table.html): NOP=4, MVI=7, LXI=10, MOV=5 (7 via
//! M), CALL=17, RET=5, HLT=7. The full opcode set lands with M2 (TST8080).

/// Memory bus: the only way the CPU reaches memory.
pub trait Bus {
    fn read(&mut self, addr: u16) -> u8;
    fn write(&mut self, addr: u16, v: u8);
}

/// Cpu register file. Flag byte layout (8080): bit7 S, bit6 Z, bit4 AC,
/// bit2 P, bit0 CY; bits 5/3/1 unused (kept 0). The skeleton subset never
/// touches flags, so they stay 0 for now.
#[derive(Clone, Copy, Debug, Default)]
pub struct Cpu {
    pub a: u8,
    pub b: u8,
    pub c: u8,
    pub d: u8,
    pub e: u8,
    pub h: u8,
    pub l: u8,
    pub sp: u16,
    pub pc: u16,
    pub flags: u8,
}

/// Frame budget of the Space Invaders machine: 1.9968 MHz CPU, ~60 Hz
/// (GOAL.md: "about 33,000 cycles per frame").
pub const FRAME_CYCLES: u16 = 33_000;

/// Keyboard state handed to `Machine::run_frame` (ARCHITECTURE.md).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Keys {
    pub coin: bool,
    pub p1: bool,
    pub p2: bool,
    pub fire: bool,
    pub left: bool,
    pub right: bool,
}

/// Result of a BDOS call (the CLI's CP/M service routines).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BdosResult {
    Continue,
    Exit,
}

/// CP/M BDOS service hook: invoked when a program executes `CALL 0005h`.
pub trait Bdos {
    /// `func` is register C at the call. Returning `Exit` halts the machine.
    fn call(&mut self, machine: &mut Machine, func: u8) -> BdosResult;
}

/// Flat 64 KiB RAM bus for CP/M-style runs and unit tests.
struct SimpleBus {
    mem: Vec<u8>,
}

impl SimpleBus {
    fn new() -> Self {
        Self {
            mem: vec![0; 65_536],
        }
    }
}

impl Bus for SimpleBus {
    fn read(&mut self, addr: u16) -> u8 {
        self.mem[usize::from(addr)]
    }
    fn write(&mut self, addr: u16, v: u8) {
        self.mem[usize::from(addr)] = v;
    }
}

/// Space Invaders bus: ROM 0x0000-0x1FFF (reads 0, writes ignored), RAM
/// 0x2000-0x3FFF (work + video), mirrored again at 0x4000-0x7FFF.
struct SiBus {
    ram: Vec<u8>, // 16 KiB window for 0x0000-0x3FFF
}

impl SiBus {
    fn new() -> Self {
        Self {
            ram: vec![0; 16_384],
        }
    }
}

impl Bus for SiBus {
    fn read(&mut self, addr: u16) -> u8 {
        let a = usize::from(addr & 0x3FFF);
        if a < 0x2000 {
            0 // ROM region reads as 0 in this stub
        } else {
            self.ram[a]
        }
    }
    fn write(&mut self, addr: u16, v: u8) {
        let a = usize::from(addr & 0x3FFF);
        if a >= 0x2000 {
            self.ram[a] = v; // ROM writes ignored
        }
    }
}

/// The machine: CPU + bus (simple RAM for CP/M, Space Invaders map for play).
pub struct Machine {
    cpu: Cpu,
    bus: Box<dyn Bus>,
    halted: bool,
    bdos: Option<Box<dyn Bdos>>,
}

impl Machine {
    /// Simple flat-RAM bus for CP/M-style runs.
    pub fn new_simple() -> Self {
        Machine {
            cpu: Cpu::default(),
            bus: Box::new(SimpleBus::new()),
            halted: false,
            bdos: None,
        }
    }

    /// Space Invaders machine with hardware stubbed (GOAL.md memory map).
    pub fn space_invaders() -> Self {
        Machine {
            cpu: Cpu::default(),
            bus: Box::new(SiBus::new()),
            halted: false,
            bdos: None,
        }
    }

    pub fn cpu(&self) -> &Cpu {
        &self.cpu
    }

    pub fn cpu_mut(&mut self) -> &mut Cpu {
        &mut self.cpu
    }

    pub fn halted(&self) -> bool {
        self.halted
    }

    pub fn set_bdos(&mut self, b: Box<dyn Bdos>) {
        self.bdos = Some(b);
    }

    fn get_reg(&self, reg: u8) -> u8 {
        match reg {
            0 => self.cpu.b,
            1 => self.cpu.c,
            2 => self.cpu.d,
            3 => self.cpu.e,
            4 => self.cpu.h,
            5 => self.cpu.l,
            6 => 0, // M — handled by the caller, never reached here
            _ => self.cpu.a,
        }
    }

    fn set_reg(&mut self, reg: u8, v: u8) {
        match reg {
            0 => self.cpu.b = v,
            1 => self.cpu.c = v,
            2 => self.cpu.d = v,
            3 => self.cpu.e = v,
            4 => self.cpu.h = v,
            5 => self.cpu.l = v,
            6 => {} // M — handled by the caller
            _ => self.cpu.a = v,
        }
    }

    fn hl(&self) -> u16 {
        (u16::from(self.cpu.h) << 8) | u16::from(self.cpu.l)
    }

    /// Step one instruction; returns its cycle count.
    pub fn step(&mut self) -> u16 {
        if self.halted {
            return 0;
        }
        let pc = self.cpu.pc;
        let op = self.bus.read(pc);
        match op {
            0x00 => {
                // NOP
                self.cpu.pc = pc.wrapping_add(1);
                4
            }
            0x76 => {
                // HLT — PC rewinds to itself (stays on the HLT byte)
                self.halted = true;
                7
            }
            0x01 | 0x11 | 0x21 | 0x31 => {
                // LXI rp,dd (B / D / H / SP)
                let lo = self.bus.read(pc.wrapping_add(1));
                let hi = self.bus.read(pc.wrapping_add(2));
                match op {
                    0x01 => {
                        self.cpu.b = hi;
                        self.cpu.c = lo;
                    }
                    0x11 => {
                        self.cpu.d = hi;
                        self.cpu.e = lo;
                    }
                    0x21 => {
                        self.cpu.h = hi;
                        self.cpu.l = lo;
                    }
                    _ => self.cpu.sp = (u16::from(hi) << 8) | u16::from(lo),
                }
                self.cpu.pc = pc.wrapping_add(3);
                10
            }
            n if n & 0xC7 == 0x06 => {
                // MVI r,dd
                let reg = (n >> 3) & 7;
                let data = self.bus.read(pc.wrapping_add(1));
                if reg == 6 {
                    let hl = self.hl();
                    self.bus.write(hl, data);
                } else {
                    self.set_reg(reg, data);
                }
                self.cpu.pc = pc.wrapping_add(2);
                7
            }
            0x40..=0x7F => {
                // MOV r1,r2 (0x76 = HLT handled above)
                let dst = (op >> 3) & 7;
                let src = op & 7;
                if dst == 6 {
                    // MOV M,r
                    let v = self.get_reg(src);
                    let hl = self.hl();
                    self.bus.write(hl, v);
                    self.cpu.pc = pc.wrapping_add(1);
                    7
                } else if src == 6 {
                    // MOV r,M
                    let hl = self.hl();
                    let v = self.bus.read(hl);
                    self.set_reg(dst, v);
                    self.cpu.pc = pc.wrapping_add(1);
                    7
                } else {
                    let v = self.get_reg(src);
                    self.set_reg(dst, v);
                    self.cpu.pc = pc.wrapping_add(1);
                    5
                }
            }
            0xC9 => {
                // RET
                let sp = self.cpu.sp;
                let lo = self.bus.read(sp);
                let hi = self.bus.read(sp.wrapping_add(1));
                self.cpu.pc = (u16::from(hi) << 8) | u16::from(lo);
                self.cpu.sp = sp.wrapping_add(2);
                5
            }
            0xCD => {
                // CALL aaaa (or the BDOS hook on CALL 0005h)
                let lo = self.bus.read(pc.wrapping_add(1));
                let hi = self.bus.read(pc.wrapping_add(2));
                let target = (u16::from(hi) << 8) | u16::from(lo);
                if target == 0x0005 {
                    if let Some(mut hook) = self.bdos.take() {
                        let func = self.cpu.c;
                        let res = hook.call(self, func);
                        self.bdos = Some(hook);
                        self.cpu.pc = pc.wrapping_add(3);
                        if res == BdosResult::Exit {
                            self.halted = true;
                        }
                        return 17;
                    }
                }
                let ret = pc.wrapping_add(3);
                let sp = self.cpu.sp.wrapping_sub(2);
                self.cpu.sp = sp;
                self.bus.write(sp, (ret >> 8) as u8);
                self.bus.write(sp.wrapping_add(1), ret as u8);
                self.cpu.pc = target;
                17
            }
            _ => {
                // Stub: unknown opcodes behave as 1-byte NOPs until the full
                // decode lands with M2. Keeps run_frame from panicking on the
                // Space Invaders RAM stub.
                self.cpu.pc = pc.wrapping_add(1);
                4
            }
        }
    }

    /// Run until the frame budget is consumed; returns cycles consumed.
    pub fn run_frame(&mut self, keys: &Keys) -> u16 {
        let _ = keys;
        let mut cycles: u32 = 0;
        while cycles < u32::from(FRAME_CYCLES) && !self.halted {
            cycles += u32::from(self.step());
        }
        cycles as u16
    }
}

impl Bus for Machine {
    fn read(&mut self, addr: u16) -> u8 {
        self.bus.read(addr)
    }
    fn write(&mut self, addr: u16, v: u8) {
        self.bus.write(addr, v)
    }
}
