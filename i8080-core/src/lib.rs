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
    /// I/O port read (the 8080 `IN p` instruction). Buses without ports
    /// return 0xFF, the open-bus value.
    fn in_port(&mut self, port: u8) -> u8 {
        let _ = port;
        0xFF
    }
    /// I/O port write (the 8080 `OUT p` instruction). Buses without ports
    /// ignore it.
    fn out_port(&mut self, port: u8, v: u8) {
        let _ = (port, v);
    }
}

/// Which CPU the core executes: the 8080 itself, or the Z80 (the Z80 plan's
/// M1 `--cpu` selection). The Z80 core starts as the 8080 step loop — 8080
/// code runs unchanged — and Z80-only execution arrives in M3–M7.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum CpuKind {
    #[default]
    I8080,
    Z80,
}

/// CPU state: pc, sp, the accumulator/BCDEHL, and the flags — plus the Z80
/// alternate register set (M3) the 8080 path never touches.
#[derive(Default)]
pub struct Cpu {
    /// Which CPU this is (see [`CpuKind`]); the `--cpu` flag selects it.
    kind: CpuKind,
    pc: u16,
    sp: u16,
    a: u8,
    b: u8,
    c: u8,
    d: u8,
    e: u8,
    h: u8,
    l: u8,
    // Condition flags, laid out like the 8080's PSW (8080a-table.html "Flag
    // Byte"): S Z 0 AC 0 P 1 CY. Set by the arithmetic/logic/branch
    // instructions that land in M3.
    s: bool,
    z: bool,
    ac: bool,
    p: bool,
    cy: bool,
    // Z80 register set (M3): the alternate accumulator plus its flag byte
    // snapshot and the alternate BC/DE/HL, swapped by `EX AF,AF'` / `EXX`.
    // The 8080 path never touches them; `reset` clears them like the rest.
    a2: u8,
    f2: u8,
    b2: u8,
    c2: u8,
    d2: u8,
    e2: u8,
    h2: u8,
    l2: u8,
    /// Set by HLT; `run_cpm` stops the program when it is true.
    halted: bool,
    /// Interrupt-enable flip-flop (DI/EI); power-on is disabled.
    int_on: bool,
    /// EI seen: the enable lands only after the NEXT instruction executes
    /// (Intel manual), so `step` defers it by one.
    ei_pending: bool,
    /// Instructions executed since the CPU was created or reset (M6
    /// counters — GOAL.md's exact-count success criteria).
    instrs: u64,
    /// Cycles consumed since the CPU was created or reset, same accounting
    /// as `instrs`.
    cycles: u64,
}

impl Cpu {
    /// A fresh CPU, as after reset: everything zero, pc at 0000h.
    pub fn new() -> Cpu {
        Cpu::default()
    }

    /// A fresh CPU of the given kind (the `--cpu` selection, Z80 plan M1);
    /// the Z80 core starts as the 8080 step loop, so both kinds execute the
    /// 8080 instruction set identically until M3–M7 land Z80 execution.
    pub fn with_kind(kind: CpuKind) -> Cpu {
        Cpu {
            kind,
            ..Cpu::default()
        }
    }

    /// Which CPU this is (the `--cpu` selection).
    pub fn kind(&self) -> CpuKind {
        self.kind
    }

    /// Reset the CPU to its power-on state (the kind survives a reset).
    pub fn reset(&mut self) {
        let kind = self.kind;
        *self = Cpu::default();
        self.kind = kind;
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
    /// Restore A after an external stall: the bus can refuse a CONIN with
    /// nothing buffered (open bus), and the run loop rolls the instruction
    /// back so the guest re-executes it once a real key arrives. `in` writes
    /// no flags and no memory, so A + PC are the whole state.
    pub fn set_a(&mut self, v: u8) {
        self.a = v;
    }
    /// Restore PC with `set_a` for the same stall rollback (see `set_a`).
    pub fn set_pc(&mut self, v: u16) {
        self.pc = v;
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

    // ---- register-file / flag helpers (encodings per 8080a-table.html) ----

    /// Read register r (0=B 1=C 2=D 3=E 4=H 5=L 6=M 7=A); M is the (HL) byte.
    fn get_r<B: Bus>(&self, bus: &mut B, r: u8) -> u8 {
        match r {
            0 => self.b,
            1 => self.c,
            2 => self.d,
            3 => self.e,
            4 => self.h,
            5 => self.l,
            6 => bus.read(self.hl()),
            _ => self.a,
        }
    }

    /// Write register r; r==6 (M) writes the (HL) byte.
    fn set_r<B: Bus>(&mut self, bus: &mut B, r: u8, v: u8) {
        match r {
            0 => self.b = v,
            1 => self.c = v,
            2 => self.d = v,
            3 => self.e = v,
            4 => self.h = v,
            5 => self.l = v,
            6 => bus.write(self.hl(), v),
            _ => self.a = v,
        }
    }

    fn hl(&self) -> u16 {
        ((self.h as u16) << 8) | self.l as u16
    }

    /// Read register pair rp (0=BC 1=DE 2=HL 3=SP).
    fn get_rp(&self, rp: u8) -> u16 {
        match rp {
            0 => ((self.b as u16) << 8) | self.c as u16,
            1 => ((self.d as u16) << 8) | self.e as u16,
            2 => self.hl(),
            _ => self.sp,
        }
    }

    fn set_rp(&mut self, rp: u8, v: u16) {
        match rp {
            0 => {
                self.b = (v >> 8) as u8;
                self.c = v as u8;
            }
            1 => {
                self.d = (v >> 8) as u8;
                self.e = v as u8;
            }
            2 => {
                self.h = (v >> 8) as u8;
                self.l = v as u8;
            }
            _ => self.sp = v,
        }
    }

    /// S/Z/P from a result — the three flags every arithmetic/logic op sets.
    fn flags_szp(&mut self, r: u8) {
        self.z = r == 0;
        self.s = r & 0x80 != 0;
        self.p = r.count_ones().is_multiple_of(2);
    }

    /// The ccc condition of a branch opcode (8080a-table.html CCC field).
    fn cond(&self, op: u8) -> bool {
        match (op >> 3) & 7 {
            0 => !self.z,  // NZ
            1 => self.z,   // Z
            2 => !self.cy, // NC
            3 => self.cy,  // C
            4 => !self.p,  // PO (parity odd)
            5 => self.p,   // PE
            6 => !self.s,  // P (plus)
            _ => self.s,   // M (minus)
        }
    }

    /// Little-endian 16-bit immediate at pc; pc advances by 2.
    fn imm16<B: Bus>(&mut self, bus: &mut B) -> u16 {
        let lo = bus.read(self.pc);
        let hi = bus.read(self.pc.wrapping_add(1));
        self.pc = self.pc.wrapping_add(2);
        ((hi as u16) << 8) | lo as u16
    }

    /// Push one byte: decrement SP, then store (the 8080 stack order).
    fn push<B: Bus>(&mut self, bus: &mut B, v: u8) {
        self.sp = self.sp.wrapping_sub(1);
        bus.write(self.sp, v);
    }

    /// Pop one byte: load, then increment SP.
    fn pop<B: Bus>(&mut self, bus: &mut B) -> u8 {
        let v = bus.read(self.sp);
        self.sp = self.sp.wrapping_add(1);
        v
    }

    /// A += operand (+ carry-in). The 8080 hardware flag model, one
    /// behaviour: CY = carry out of bit 7, AC = carry out of bit 3 (the
    /// lower-nibble sum + carry-in), S/Z/P from the result.
    fn add(&mut self, operand: u8, cin: bool) {
        let (a, b, ci) = (self.a as u16, operand as u16, cin as u16);
        let sum = a + b + ci;
        self.a = sum as u8;
        self.cy = sum > 0xFF;
        self.ac = (a & 0xF) + (b & 0xF) + ci > 0xF;
        self.flags_szp(self.a);
    }

    /// A -= operand (- borrow-in). Subtraction is two's-complement addition
    /// on the hardware, so AC = carry out of bit 3 of that addition = NO
    /// borrow out of bit 3 (the complement of the CY convention below).
    fn sub(&mut self, operand: u8, bin: bool) {
        let a = self.a;
        let bi = bin as u8;
        self.a = a.wrapping_sub(operand).wrapping_sub(bi);
        self.cy = (a as u16) < (operand as u16) + u16::from(bi);
        self.ac = (a & 0xF) >= (operand & 0xF) + bi;
        self.flags_szp(self.a);
    }

    /// Compare: A - operand, flags set, A unchanged (CMP/CPI). Same
    /// no-borrow AC model as `sub`.
    fn cmp(&mut self, operand: u8) {
        let a = self.a;
        let result = a.wrapping_sub(operand);
        self.cy = (a as u16) < operand as u16;
        self.ac = (a & 0xF) >= (operand & 0xF);
        self.flags_szp(result);
    }

    /// Logic result into A: CY and AC reset, S/Z/P set (ANA/ORA/XRA + imm).
    /// Logical ops (ANA/ANI/ORA/ORI/XRA/XRI): CY reset, S/Z/P from the
    /// result.  AC differs by op class, per the 8080 hardware model the
    /// oracles demand:
    /// - AND (ANA/ANI): AC = logical OR of bit 3 of the two operands —
    ///   Intel manual ch.1: "The 8080 logical AND instructions set the
    ///   [auxiliary carry] flag to reflect the logical OR of bit 3 of the
    ///   values involved in the AND operation"; CPUTEST test 01A7H's record
    ///   (f=56H after `ANA B` with A=00h, B=F9h) and ANA A's record (46H)
    ///   both match.
    /// - OR/XOR (ORA/ORI/XRA/XRI): AC reset — CPUTEST's XRA records expect
    ///   f=86H/46H (AC=0) for operand pairs where a3|b3 would set it, and
    ///   its ORA records leave the snapshot unchanged (AC=0) even with bit
    ///   3 set in both operands; TST8080 relies on `ORA A` clearing AC
    ///   before DAA.
    ///
    /// `operand` is the pre-op register/immediate byte; `self.a` is still
    /// the pre-op accumulator when this is called.
    fn logic(&mut self, result: u8, operand: u8, is_and: bool) {
        self.ac = is_and && ((self.a & 0x08) | (operand & 0x08)) != 0;
        self.a = result;
        self.cy = false;
        self.flags_szp(result);
    }

    /// The PSW flags byte for PUSH PSW: S Z 0 AC 0 P 1 CY.
    fn psw(&self) -> u8 {
        let mut f = 0x02u8; // bit 1 is hardwired to 1
        if self.s {
            f |= 0x80;
        }
        if self.z {
            f |= 0x40;
        }
        if self.ac {
            f |= 0x10;
        }
        if self.p {
            f |= 0x04;
        }
        if self.cy {
            f |= 0x01;
        }
        f
    }

    fn set_psw(&mut self, f: u8) {
        self.s = f & 0x80 != 0;
        self.z = f & 0x40 != 0;
        self.ac = f & 0x10 != 0;
        self.p = f & 0x04 != 0;
        self.cy = f & 0x01 != 0;
    }

    /// Instructions executed since the CPU was created or `reset` last.
    /// `run_cpm` counts the emulated BDOS trap (pc 0005h) as two
    /// instructions and the halt at 0000h as one, matching the accounting
    /// of the superzazu/8080 reference that GOAL.md's counts come from.
    pub fn instructions(&self) -> u64 {
        self.instrs
    }

    /// Cycles consumed since the CPU was created or `reset` last, with the
    /// same accounting as `instructions()`.
    pub fn cycles(&self) -> u64 {
        self.cycles
    }

    /// Whether interrupts are enabled (DI/EI). Power-on is disabled; EI
    /// turns them on after the next instruction has executed, DI turns them
    /// off at once (Intel 8080 manual).
    pub fn int_enabled(&self) -> bool {
        self.int_on
    }

    /// Acknowledge an interrupt: the hardware fetches a RST during INTA, so
    /// this pushes the PC and jumps to `target` (0008h for the 0xCF vector,
    /// 0010h for 0xD7), accounted like an RST — 11 cycles, one instruction.
    pub fn int_ack<B: Bus>(&mut self, bus: &mut B, target: u16) {
        let ret = self.pc;
        self.push(bus, (ret >> 8) as u8);
        self.push(bus, ret as u8);
        self.pc = target;
        self.instrs += 1;
        self.cycles += 11;
    }

    /// Add cycles/instructions for an emulated (non-8080-code) event — the
    /// BDOS trap and the 0000h halt in `run_cpm`. Private: only the runner
    /// accounts those.
    fn add_emulated(&mut self, instrs: u64, cycles: u64) {
        self.instrs += instrs;
        self.cycles += cycles;
    }

    /// Execute one instruction; returns the cycles it used. M3 implements the
    /// full instruction set TST8080 exercises (data transfer, arithmetic,
    /// logic, increment/decrement, branch, stack and machine control). Truly
    /// undefined / 8085-only opcodes are no-ops, so `step` never panics.
    /// Every call bumps the instruction/cycle counters.
    pub fn step<B: Bus>(&mut self, bus: &mut B) -> u8 {
        // Peek the opcode: EI's enable must land only after the NEXT
        // instruction has executed (Intel manual), and `execute` re-reads it.
        let op = bus.read(self.pc);
        let cyc = self.execute(bus);
        self.instrs += 1;
        self.cycles += u64::from(cyc);
        if self.ei_pending && op != 0xFB {
            self.int_on = true;
            self.ei_pending = false;
        }
        cyc
    }

    /// The Z80 opcodes the 8080 decode gets wrong or misses (M3/M4): the
    /// two register swaps, the relative-jump family, the ED instructions the
    /// mini program needs and the whole CB prefix group. `None` = not handled here; the 8080 decode runs
    /// (pc untouched, so an unknown `ED` still consumes its opcode first,
    /// as the 8080 illegal-opcode path does). T-cycle values are
    /// placeholders from the common Z80 timing tables — nothing asserts
    /// Z80 cycles until M6 pins them against a reference.
    fn z80_step<B: Bus>(&mut self, bus: &mut B, op: u8) -> Option<u8> {
        match op {
            0x08 => {
                // EX AF,AF': swap A and the whole flag byte (the 8080's
                // 08 is a no-op; the Z80 repurposes the slot).
                let (a, f) = (self.a, self.psw());
                (self.a, self.a2) = (self.a2, a);
                self.set_psw(self.f2);
                self.f2 = f;
                Some(4)
            }
            0x10 => {
                // DJNZ e: B <- B-1, jump to pc+e while B != 0.
                let e = bus.read(self.pc) as i8;
                self.pc = self.pc.wrapping_add(1);
                self.b = self.b.wrapping_sub(1);
                if self.b != 0 {
                    self.pc = (self.pc as i16).wrapping_add(i16::from(e)) as u16;
                    Some(8)
                } else {
                    Some(5)
                }
            }
            0x18 | 0x20 | 0x28 | 0x30 | 0x38 => {
                // JR e / JR NZ / JR Z / JR NC / JR C (the 8080's 30/38
                // RIM/SIM slots become conditional jumps on the Z80).
                let e = bus.read(self.pc) as i8;
                self.pc = self.pc.wrapping_add(1);
                let taken = match op {
                    0x18 => true,
                    0x20 => !self.z,
                    0x28 => self.z,
                    0x30 => !self.cy,
                    _ => self.cy,
                };
                if taken {
                    self.pc = (self.pc as i16).wrapping_add(i16::from(e)) as u16;
                }
                Some(if taken { 12 } else { 7 })
            }
            0xD9 => {
                // EXX: swap BC/DE/HL with the alternate set (the 8080's
                // D9 is a no-op; C9 stays RET on both).
                let (b, c, d, e, h, l) = (self.b, self.c, self.d, self.e, self.h, self.l);
                (self.b, self.b2) = (self.b2, b);
                (self.c, self.c2) = (self.c2, c);
                (self.d, self.d2) = (self.d2, d);
                (self.e, self.e2) = (self.e2, e);
                (self.h, self.h2) = (self.h2, h);
                (self.l, self.l2) = (self.l2, l);
                Some(4)
            }
            0xED => {
                // ED prefix: only the three the mini program needs so far
                // (LDIR/RLD/NEG); the rest land in M5 and fall through.
                let sub = bus.read(self.pc);
                match sub {
                    0xB0 => {
                        // LDIR: (DE) <- (HL), DE/HL/BC step, while BC != 0
                        // (BC=0 copies 65536 bytes, as on hardware).
                        self.pc = self.pc.wrapping_add(1);
                        let count = {
                            let bc = ((self.b as u16) << 8) | self.c as u16;
                            if bc == 0 {
                                65_536u32
                            } else {
                                u32::from(bc)
                            }
                        };
                        for _ in 0..count {
                            let v = bus.read(self.hl());
                            let de = ((self.d as u16) << 8) | self.e as u16;
                            bus.write(de, v);
                            self.set_rp(2, self.hl().wrapping_add(1));
                            self.set_rp(1, de.wrapping_add(1));
                            let bc = ((self.b as u16) << 8) | self.c as u16;
                            self.set_rp(0, bc.wrapping_sub(1));
                        }
                        let cyc = 5 + 16 * count;
                        Some(u8::try_from(cyc).unwrap_or(u8::MAX))
                    }
                    0x67 => {
                        // RLD: (HL) nibbles rotate left, A's low nibble in:
                        // A[3:0] <- (HL)[7:4], (HL)[7:4] <- (HL)[3:0],
                        // (HL)[3:0] <- A[3:0]. H resets, C untouched; the
                        // S/Z/P-V effects pin down in M5 against ZEXDOC.
                        self.pc = self.pc.wrapping_add(1);
                        let m = bus.read(self.hl());
                        let low = self.a & 0x0F;
                        self.a = (self.a & 0xF0) | (m >> 4);
                        bus.write(self.hl(), ((m & 0x0F) << 4) | low);
                        self.ac = false;
                        Some(8)
                    }
                    0x44 => {
                        // NEG: A <- -A; S/Z/P-V from the result, H=1 unless
                        // the low nibble was 0, C=1 unless A was 0 (N=1 is
                        // the flag byte's hardwired bit 1 in this model).
                        self.pc = self.pc.wrapping_add(1);
                        let a = self.a;
                        let r = 0u8.wrapping_sub(a);
                        self.a = r;
                        self.ac = a & 0x0F != 0;
                        self.cy = a != 0;
                        self.flags_szp(r);
                        Some(11)
                    }
                    _ => None, // other ED groups: M5, 8080 path for now
                }
            }
            0xCB => {
                // CB prefix group (M4): the eight shifts/rotates, SET/RES
                // and BIT on all eight registers. Documented flag table
                // (Zilog UM0080, scoped to ZEXDOC's masks — .git/
                // openloop-ref/zexdoc.z80 rotz80 D7h / bitz80 53h): the
                // shift family sets S/Z/P-V from the result (P-V = parity
                // of the result), H=0, C = the bit shifted out; SET/RES
                // leave every flag alone; BIT sets Z=(!bit), P-V=Z, H=1,
                // never C, and S only on bit 7. T-cycles from the common
                // table (placeholders until M6).
                let sub = bus.read(self.pc);
                self.pc = self.pc.wrapping_add(1);
                let r = sub & 7;
                let v = self.get_r(bus, r);
                match sub & 0xC0 {
                    0x00 => {
                        // RLC RRC RL RR SLA SRA SLL SRL (bits 5-3 select).
                        let (res, cout) = match (sub >> 3) & 7 {
                            0 => (v.rotate_left(1), v >> 7),
                            1 => (v.rotate_right(1), v & 1),
                            2 => ((v << 1) | self.cy as u8, v >> 7),
                            3 => ((v >> 1) | ((self.cy as u8) << 7), v & 1),
                            4 => (v << 1, v >> 7),
                            5 => ((v >> 1) | (v & 0x80), v & 1),
                            6 => ((v << 1) | 1, v >> 7), // SLL (undocumented SHL)
                            _ => (v >> 1, v & 1),
                        };
                        self.set_r(bus, r, res);
                        self.ac = false;
                        self.cy = cout != 0;
                        self.flags_szp(res);
                        Some(if r == 6 { 15 } else { 8 })
                    }
                    0x40 | 0x80 => {
                        // SET/RES b,r: no flag effect at all.
                        let mask = 1u8 << ((sub >> 3) & 7);
                        let res = if sub & 0x40 != 0 { v | mask } else { v & !mask };
                        self.set_r(bus, r, res);
                        Some(if r == 6 { 15 } else { 8 })
                    }
                    _ => {
                        // BIT b,r: Z/P-V = (!bit), H=1, C untouched, S only
                        // on bit 7; the register itself is never written.
                        let bit = v & (1u8 << ((sub >> 3) & 7));
                        self.z = bit == 0;
                        self.p = bit == 0;
                        self.ac = true;
                        if (sub >> 3) & 7 == 7 {
                            self.s = bit != 0;
                        }
                        Some(if r == 6 { 12 } else { 8 })
                    }
                }
            }
            _ => None,
        }
    }

    fn execute<B: Bus>(&mut self, bus: &mut B) -> u8 {
        let op = bus.read(self.pc);
        self.pc = self.pc.wrapping_add(1);
        // Z80 layer (M3): opcodes that mean something else on the Z80
        // (`EX AF,AF'`, `EXX`, `DJNZ`, the JR family, the ED instructions
        // the mini program needs) intercept before the 8080 decode; pc
        // already points past the opcode, as in the 8080 match below.
        // Everything else — including the ED groups M5 fills in —
        // falls through to the 8080 instruction set unchanged.
        if self.kind == CpuKind::Z80 {
            if let Some(cyc) = self.z80_step(bus, op) {
                return cyc;
            }
        }
        match op {
            // ---- data transfer ----
            0x00 => 4, // NOP
            0x01 | 0x11 | 0x21 | 0x31 => {
                let rp = (op >> 4) & 3; // LXI rp,data
                let v = self.imm16(bus);
                self.set_rp(rp, v);
                10
            }
            0x02 | 0x12 => {
                // STAX rp (BC/DE): (rp) <- A
                let rp = (op >> 4) & 3;
                let addr = self.get_rp(rp);
                bus.write(addr, self.a);
                7
            }
            0x0A | 0x1A => {
                // LDAX rp (BC/DE): A <- (rp)
                let rp = (op >> 4) & 3;
                let addr = self.get_rp(rp);
                self.a = bus.read(addr);
                7
            }
            0x22 => {
                // SHLD addr: (addr) <- L, (addr+1) <- H
                let addr = self.imm16(bus);
                bus.write(addr, self.l);
                bus.write(addr.wrapping_add(1), self.h);
                16
            }
            0x2A => {
                // LHLD addr: L <- (addr), H <- (addr+1)
                let addr = self.imm16(bus);
                self.l = bus.read(addr);
                self.h = bus.read(addr.wrapping_add(1));
                16
            }
            0x32 => {
                // STA addr
                let addr = self.imm16(bus);
                bus.write(addr, self.a);
                13
            }
            0x3A => {
                // LDA addr
                let addr = self.imm16(bus);
                self.a = bus.read(addr);
                13
            }
            0xEB => {
                // XCHG: swap HL and DE
                let (h, l, d, e) = (self.h, self.l, self.d, self.e);
                (self.h, self.l, self.d, self.e) = (d, e, h, l);
                4
            }
            // ---- increment / decrement ----
            0x03 | 0x13 | 0x23 | 0x33 => {
                let rp = (op >> 4) & 3; // INX rp
                let v = self.get_rp(rp);
                self.set_rp(rp, v.wrapping_add(1));
                5
            }
            0x0B | 0x1B | 0x2B | 0x3B => {
                let rp = (op >> 4) & 3; // DCX rp
                let v = self.get_rp(rp);
                self.set_rp(rp, v.wrapping_sub(1));
                5
            }
            0x04 | 0x0C | 0x14 | 0x1C | 0x24 | 0x2C | 0x3C => {
                let r = (op >> 3) & 7; // INR r (carry untouched)
                let v = self.get_r(bus, r);
                let result = v.wrapping_add(1);
                self.ac = (v & 0xF) + 1 > 0xF;
                self.set_r(bus, r, result);
                self.flags_szp(result);
                5
            }
            0x34 => {
                // INR M
                let v = bus.read(self.hl());
                let result = v.wrapping_add(1);
                self.ac = (v & 0xF) + 1 > 0xF;
                bus.write(self.hl(), result);
                self.flags_szp(result);
                10
            }
            0x05 | 0x0D | 0x15 | 0x1D | 0x25 | 0x2D | 0x3D => {
                let r = (op >> 3) & 7; // DCR r (carry untouched)
                let v = self.get_r(bus, r);
                let result = v.wrapping_sub(1);
                // Hardware model: AC = no borrow out of bit 3.
                self.ac = v & 0xF != 0;
                self.set_r(bus, r, result);
                self.flags_szp(result);
                5
            }
            0x35 => {
                // DCR M
                let v = bus.read(self.hl());
                let result = v.wrapping_sub(1);
                self.ac = v & 0xF != 0;
                bus.write(self.hl(), result);
                self.flags_szp(result);
                10
            }
            // ---- 16-bit add ----
            0x09 | 0x19 | 0x29 | 0x39 => {
                let rp = (op >> 4) & 3; // DAD rp: HL += rp, only CY
                let sum = u32::from(self.hl()) + u32::from(self.get_rp(rp));
                self.h = (sum >> 8) as u8;
                self.l = sum as u8;
                self.cy = sum > 0xFFFF;
                10
            }
            // ---- MVI ----
            0x06 | 0x0E | 0x16 | 0x1E | 0x26 | 0x2E | 0x3E => {
                let r = (op >> 3) & 7; // MVI r,data
                let data = bus.read(self.pc);
                self.pc = self.pc.wrapping_add(1);
                self.set_r(bus, r, data);
                7
            }
            0x36 => {
                // MVI M,data
                let data = bus.read(self.pc);
                self.pc = self.pc.wrapping_add(1);
                bus.write(self.hl(), data);
                10
            }
            // ---- accumulator / rotate ----
            0x07 => {
                // RLC
                let bit = self.a >> 7;
                self.a = (self.a << 1) | bit;
                self.cy = bit != 0;
                4
            }
            0x0F => {
                // RRC
                let bit = self.a & 1;
                self.a = (self.a >> 1) | (bit << 7);
                self.cy = bit != 0;
                4
            }
            0x17 => {
                // RAL (rotate left through carry)
                let bit = self.a >> 7;
                let cin = self.cy as u8;
                self.a = (self.a << 1) | cin;
                self.cy = bit != 0;
                4
            }
            0x1F => {
                // RAR (rotate right through carry)
                let bit = self.a & 1;
                let cin = self.cy as u8;
                self.a = (self.a >> 1) | (cin << 7);
                self.cy = bit != 0;
                4
            }
            0x27 => self.daa(),
            0x2F => {
                self.a = !self.a; // CMA (no flags)
                4
            }
            0x37 => {
                self.cy = true; // STC
                4
            }
            0x3F => {
                self.cy = !self.cy; // CMC
                4
            }
            // ---- MOV r1,r2 (01dddsss); 0x76 is HLT ----
            0x40..=0x7F if op != 0x76 => {
                let dst = (op >> 3) & 7;
                let src = op & 7;
                let v = self.get_r(bus, src);
                self.set_r(bus, dst, v);
                if dst == 6 || src == 6 {
                    7
                } else {
                    5
                }
            }
            0x76 => {
                self.halted = true; // HLT
                7
            }
            // ---- arithmetic / logic on a register (source sss = op & 7) ----
            0x80..=0x87 => {
                let v = self.get_r(bus, op & 7); // ADD r
                self.add(v, false);
                if op & 7 == 6 {
                    7
                } else {
                    4
                }
            }
            0x88..=0x8F => {
                let v = self.get_r(bus, op & 7); // ADC r
                let cin = self.cy;
                self.add(v, cin);
                if op & 7 == 6 {
                    7
                } else {
                    4
                }
            }
            0x90..=0x97 => {
                let v = self.get_r(bus, op & 7); // SUB r
                self.sub(v, false);
                if op & 7 == 6 {
                    7
                } else {
                    4
                }
            }
            0x98..=0x9F => {
                let v = self.get_r(bus, op & 7); // SBB r
                let bin = self.cy;
                self.sub(v, bin);
                if op & 7 == 6 {
                    7
                } else {
                    4
                }
            }
            0xA0..=0xA7 => {
                let v = self.get_r(bus, op & 7); // ANA r
                let a = self.a;
                self.logic(a & v, v, true);
                if op & 7 == 6 {
                    7
                } else {
                    4
                }
            }
            0xA8..=0xAF => {
                let v = self.get_r(bus, op & 7); // XRA r
                let a = self.a;
                self.logic(a ^ v, v, false);
                if op & 7 == 6 {
                    7
                } else {
                    4
                }
            }
            0xB0..=0xB7 => {
                let v = self.get_r(bus, op & 7); // ORA r
                let a = self.a;
                self.logic(a | v, v, false);
                if op & 7 == 6 {
                    7
                } else {
                    4
                }
            }
            0xB8..=0xBF => {
                let v = self.get_r(bus, op & 7); // CMP r
                self.cmp(v);
                if op & 7 == 6 {
                    7
                } else {
                    4
                }
            }
            // ---- accumulator immediate ----
            0xC6 => {
                let d = bus.read(self.pc); // ADI
                self.pc = self.pc.wrapping_add(1);
                self.add(d, false);
                7
            }
            0xCE => {
                let d = bus.read(self.pc); // ACI
                self.pc = self.pc.wrapping_add(1);
                let cin = self.cy;
                self.add(d, cin);
                7
            }
            0xD6 => {
                let d = bus.read(self.pc); // SUI
                self.pc = self.pc.wrapping_add(1);
                self.sub(d, false);
                7
            }
            0xDE => {
                let d = bus.read(self.pc); // SBI
                self.pc = self.pc.wrapping_add(1);
                let bin = self.cy;
                self.sub(d, bin);
                7
            }
            0xE6 => {
                let d = bus.read(self.pc); // ANI
                self.pc = self.pc.wrapping_add(1);
                let a = self.a;
                self.logic(a & d, d, true);
                7
            }
            0xEE => {
                let d = bus.read(self.pc); // XRI
                self.pc = self.pc.wrapping_add(1);
                let a = self.a;
                self.logic(a ^ d, d, false);
                7
            }
            0xF6 => {
                let d = bus.read(self.pc); // ORI
                self.pc = self.pc.wrapping_add(1);
                let a = self.a;
                self.logic(a | d, d, false);
                7
            }
            0xFE => {
                let d = bus.read(self.pc); // CPI
                self.pc = self.pc.wrapping_add(1);
                self.cmp(d);
                7
            }
            // ---- branch ----
            0xC3 => {
                let t = self.imm16(bus); // JMP
                self.pc = t;
                10
            }
            0xC2 | 0xCA | 0xD2 | 0xDA | 0xE2 | 0xEA | 0xF2 | 0xFA => {
                let t = self.imm16(bus); // J cc
                if self.cond(op) {
                    self.pc = t;
                }
                10
            }
            0xCD => {
                // CALL
                let t = self.imm16(bus);
                let ret = self.pc;
                self.push(bus, (ret >> 8) as u8);
                self.push(bus, ret as u8);
                self.pc = t;
                17
            }
            0xC4 | 0xCC | 0xD4 | 0xDC | 0xE4 | 0xEC | 0xF4 | 0xFC => {
                let t = self.imm16(bus); // C cc
                if self.cond(op) {
                    let ret = self.pc;
                    self.push(bus, (ret >> 8) as u8);
                    self.push(bus, ret as u8);
                    self.pc = t;
                    17
                } else {
                    11
                }
            }
            0xC9 => {
                // RET
                let lo = self.pop(bus);
                let hi = self.pop(bus);
                self.pc = ((hi as u16) << 8) | lo as u16;
                10
            }
            0xC0 | 0xC8 | 0xD0 | 0xD8 | 0xE0 | 0xE8 | 0xF0 | 0xF8 => {
                // R cc: 11 cycles taken, 5 not taken (pastraiser's 8080
                // opcode table, "11/5" — the one value the M3 model had
                // wrong; the exact-count fit over all four reference
                // programs — tests/m6_counts.rs asserts two of them —
                // requires 5).
                if self.cond(op) {
                    let lo = self.pop(bus);
                    let hi = self.pop(bus);
                    self.pc = ((hi as u16) << 8) | lo as u16;
                    11
                } else {
                    5
                }
            }
            0xC7 | 0xCF | 0xD7 | 0xDF | 0xE7 | 0xEF | 0xF7 | 0xFF => {
                let n = (op >> 3) & 7; // RST n -> n*8
                let ret = self.pc;
                self.push(bus, (ret >> 8) as u8);
                self.push(bus, ret as u8);
                self.pc = u16::from(n) * 8;
                11
            }
            0xE9 => {
                self.pc = self.hl(); // PCHL
                5
            }
            // ---- stack ----
            0xC5 | 0xD5 | 0xE5 | 0xF5 => {
                let rp = (op >> 4) & 3; // PUSH rp (3 = PSW)
                let (hi, lo) = if rp == 3 {
                    (self.a, self.psw())
                } else {
                    let v = self.get_rp(rp);
                    ((v >> 8) as u8, v as u8)
                };
                self.push(bus, hi);
                self.push(bus, lo);
                11
            }
            0xC1 | 0xD1 | 0xE1 | 0xF1 => {
                let rp = (op >> 4) & 3; // POP rp (3 = PSW)
                let lo = self.pop(bus);
                let hi = self.pop(bus);
                if rp == 3 {
                    self.a = hi;
                    self.set_psw(lo);
                } else {
                    self.set_rp(rp, ((hi as u16) << 8) | lo as u16);
                }
                10
            }
            0xE3 => {
                // XTHL: swap HL with the word at (SP)
                let lo = bus.read(self.sp);
                let hi = bus.read(self.sp.wrapping_add(1));
                let (tl, th) = (self.l, self.h);
                self.l = lo;
                self.h = hi;
                bus.write(self.sp, tl);
                bus.write(self.sp.wrapping_add(1), th);
                18
            }
            0xF9 => {
                self.sp = self.hl(); // SPHL
                5
            }
            // ---- I/O ----
            0xDB => {
                // IN p: A <- port p. The Space Invaders bus answers ports
                // 1/2/3; the CP/M bus has no ports (open-bus 0xFF).
                let port = bus.read(self.pc);
                self.pc = self.pc.wrapping_add(1);
                self.a = bus.in_port(port);
                10
            }
            0xD3 => {
                // OUT p: port <- A. Sounds on the SI machine; ignored by CPM.
                let port = bus.read(self.pc);
                self.pc = self.pc.wrapping_add(1);
                bus.out_port(port, self.a);
                10
            }
            // ---- machine control (Intel 8080 manual) ----
            0xF3 => {
                // DI: interrupts off at once, and a pending EI is cancelled.
                self.int_on = false;
                self.ei_pending = false;
                4
            }
            0xFB => {
                // EI: interrupts on after the next instruction (see `step`).
                self.ei_pending = true;
                4
            }
            // Undefined on the 8080 / 8085-only (RIM SIM): no-op.
            _ => 4,
        }
    }

    /// DAA: adjust A to packed BCD (Intel manual 3-19, 8080a-table.html).
    /// (1) lower nibble > 9 or AC set -> add 6; (2) upper nibble now > 9,
    /// or CY set, or that first addition carried out of bit 7 -> add 0x60
    /// and set CY. AC is rewritten as the carry out of bit 3 of the first
    /// correction step (hardware model: no bit-3 carry -> AC cleared, which
    /// is what CPUTEST 0067H expects).
    ///
    /// The upper test takes the first addition's carry-out of bit 7, not
    /// its half-carry: with only a half-carry (e.g. A=0Fh, AC=CY=0 ->
    /// 15h) no upper correction runs. Verified against the 8080EXM
    /// `<daa,cma,stc,cmc>` group oracle (expected crc bb3f030c, which
    /// covers every (A, AC, CY) input state) in tests/m6_daa.rs.
    fn daa(&mut self) -> u8 {
        let mut a = self.a;
        let mut cy = self.cy;
        let mut kc = false;
        let mut c7 = false; // carry out of bit 7 of the first addition
        if (a & 0x0F) > 9 || self.ac {
            kc = (a & 0x0F) + 6 > 0x0F;
            c7 = a >= 0xFA; // a + 6 overflows 8 bits
            a = a.wrapping_add(6);
        }
        if (a & 0xF0) > 0x90 || cy || c7 {
            a = a.wrapping_add(0x60);
            cy = true;
        }
        self.a = a;
        self.cy = cy;
        self.ac = kc;
        self.flags_szp(a);
        4
    }
}

/// CP/M BDOS bus: the 64K memory a .COM program runs in (loaded at 0100h),
/// `CALL 5` with fn 2/9 printing into `out` (NUL is never recorded — the
/// console is terminal-like), fn 0 or a jump to 0000h halting.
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
/// string at DE (a NUL prints nothing, like on a terminal) — then return to
/// the address the CALL pushed. Returns the total cycles executed.
///
/// Counting convention (GOAL.md's exact counts come from the superzazu/8080
/// reference, whose accounting this mirrors): every intercepted BDOS trap
/// counts as two emulated instructions — the dispatch at 0005h and the
/// return to the caller — totalling 20 cycles, and a program ending at
/// 0000h counts one halt instruction of 10 cycles. Verified against all
/// four reference programs: TST8080 651/4924, 8080PRE 1061/7817,
/// CPUTEST 33971311/255653383, 8080EXM 2919050698/23803381171.
pub fn run_cpm(cpu: &mut Cpu, bus: &mut CpmBus) -> u64 {
    cpu.pc = 0x0100; // CP/M loads a .COM at 0100h and starts there (GOAL.md)
    let mut cycles = 0u64;
    while !bus.halted && !cpu.halted {
        if cpu.pc == 0x0000 {
            // The program jumped to 0000h: CP/M exit. One halt instruction.
            cpu.add_emulated(1, 10);
            cycles += 10;
            bus.halted = true;
            break;
        }
        if cpu.pc == 0x0005 {
            // BDOS dispatch (the return address is on the stack): the trap
            // and the return it performs, two emulated instructions.
            cpu.add_emulated(2, 20);
            cycles += 20;
            // The emulated console is a terminal, and a terminal shows
            // nothing for NUL (00h) — so fn 2/9 never record it. CPUTEST.COM
            // exercises this: its command-tail check at 214Fh fails on a
            // tail-less run and it "prints" E=0 six times through the fn 2
            // wrapper at 20BDh; the known-good reference trace (superzazu/8080
            // README) shows its output with no NULs, and raw NULs make text
            // tools (grep) treat a captured log as binary. CR/LF/BEL are real
            // terminal characters and are recorded.
            match cpu.c {
                0 => {
                    bus.halted = true;
                    break;
                }
                2 => {
                    if cpu.e != 0 {
                        bus.out.push(cpu.e);
                    }
                }
                9 => {
                    let mut addr = ((cpu.d as u16) << 8) | cpu.e as u16;
                    loop {
                        let ch = bus.read(addr);
                        if ch == b'$' {
                            break;
                        }
                        if ch != 0 {
                            bus.out.push(ch);
                        }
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

/// Cycles per video frame: 1.9968 MHz / 60 fps = 33,280 (GOAL.md: "about
/// 33,000 cycles per frame").
pub const SI_FRAME_CYCLES: u64 = 33_280;

/// Cycles from the frame start to the first interrupt: video line 96 of 224
/// (invaders-hardware.html — "0xc7 ... correspond to lines 96 and 224"; the
/// 0xD7 interrupt sits at the end of the picture, i.e. the frame boundary).
pub const SI_IRQ1_CYCLES: u64 = SI_FRAME_CYCLES * 96 / 224; // 14,262

/// Space Invaders hardware bus (GOAL.md "The machine",
/// .git/openloop-ref/invaders-hardware.html):
///
/// - ROM 0000-1FFF: readable, writes ignored;
/// - work RAM 2000-23FF, mirrored from 4000 (4000-43FF reaches the same cells);
/// - video RAM 2400-3FFF (byte 2400 is the lower-left corner of the rotated
///   picture, 3FFF the upper-right);
/// - everything else: open bus — reads 0xFF, writes ignored;
/// - port 1 inputs, active high: bit 0 coin, bit 1 2P start, bit 2 1P start,
///   bit 3 always 1, bit 4 fire, bit 5 left, bit 6 right;
/// - port 2: write bits 0-2 = shift offset; read = DIP/ship config (zero);
/// - port 3: read = `(shift_reg >> (8 - offset)) & 0xFF`; write = sound;
/// - port 4: write = shift data — the 16-bit register shifts right by 8 and
///   the new byte takes the high half;
/// - port 5 write = sound, port 6 = watchdog: accepted and ignored;
/// - two interrupts per frame: 0xCF (RST 1, to 0008h) at line 96 and 0xD7
///   (RST 2, to 0010h) at the end of the picture (line 224).
pub struct SiBus {
    rom: [u8; 0x2000],
    ram: [u8; 0x0400],
    vram: [u8; 0x1C00],
    /// Pending port-1 key pulses: `set_inputs` ORs them in, the next port-1
    /// read returns them and clears them — a tap is one short step, a hold
    /// keeps re-pulsing (terminals send no key-release events).
    pulses: u8,
    /// Port-2 read configuration (DIP switches / ship count); the game does
    /// not read it, so it stays zero.
    port2: u8,
    shift_reg: u16,
    shift_off: u8,
    /// CPU cycles seen so far, fed by the runner via `note_cycles`.
    seen: u64,
    irq_pending: Option<u8>,
}

impl SiBus {
    /// A machine with `rom` loaded at 0000h (zero-padded up to 8K).
    pub fn new(rom: &[u8]) -> SiBus {
        assert!(rom.len() <= 0x2000, "ROM image overflows 0000-1FFF");
        let mut bus = SiBus {
            rom: [0; 0x2000],
            ram: [0; 0x0400],
            vram: [0; 0x1C00],
            pulses: 0,
            port2: 0,
            shift_reg: 0,
            shift_off: 0,
            seen: 0,
            irq_pending: None,
        };
        bus.rom[..rom.len()].copy_from_slice(rom);
        bus
    }

    /// Queue key pulses on port 1 (GOAL.md's bit layout). A pulse survives
    /// until the next port-1 read, which returns it and clears it.
    pub fn set_inputs(&mut self, bits: u8) {
        self.pulses |= bits & 0x7F; // bit 7 not connected; bit 3 hardwired 1
    }

    /// Take the pending interrupt instruction (0xCF or 0xD7), if any.
    pub fn take_irq(&mut self) -> Option<u8> {
        self.irq_pending.take()
    }

    /// Feed the CPU's total cycle count; queues the interrupts for the video
    /// lines crossed since the previous call (0xCF at line 96, 0xD7 at the
    /// frame end). The most recent event wins.
    pub fn note_cycles(&mut self, total: u64) {
        if total <= self.seen {
            return;
        }
        let frame = SI_FRAME_CYCLES;
        let mut f = self.seen / frame;
        loop {
            let irq1 = f * frame + SI_IRQ1_CYCLES;
            let irq2 = (f + 1) * frame; // end of frame f == line 224
            if irq1 > self.seen && irq1 <= total {
                self.irq_pending = Some(0xCF);
            }
            if irq2 > self.seen && irq2 <= total {
                self.irq_pending = Some(0xD7);
            }
            if (f + 1) * frame > total {
                break;
            }
            f += 1;
        }
        self.seen = total;
    }

    /// Video byte for the renderer (2400-3FFF; 0 outside that range).
    pub fn vram(&self, addr: u16) -> u8 {
        if (0x2400..=0x3FFF).contains(&addr) {
            self.vram[(addr - 0x2400) as usize]
        } else {
            0
        }
    }
}

impl Bus for SiBus {
    fn read(&mut self, addr: u16) -> u8 {
        match addr {
            0x0000..=0x1FFF => self.rom[addr as usize],
            0x2000..=0x23FF => self.ram[(addr - 0x2000) as usize],
            0x2400..=0x3FFF => self.vram[(addr - 0x2400) as usize],
            0x4000..=0x43FF => self.ram[(addr - 0x4000) as usize], // RAM mirror
            _ => 0xFF,                                             // open bus
        }
    }

    fn write(&mut self, addr: u16, v: u8) {
        match addr {
            0x2000..=0x23FF => self.ram[(addr - 0x2000) as usize] = v,
            0x2400..=0x3FFF => self.vram[(addr - 0x2400) as usize] = v,
            0x4000..=0x43FF => self.ram[(addr - 0x4000) as usize] = v, // mirror
            _ => {} // ROM and open space: ignored
        }
    }

    fn in_port(&mut self, port: u8) -> u8 {
        match port {
            1 => {
                let v = self.pulses | 0x08; // bit 3 is always 1
                self.pulses = 0; // the read consumes the pulse
                v
            }
            2 => self.port2,
            3 => (self.shift_reg >> (8 - u16::from(self.shift_off & 7))) as u8,
            _ => 0xFF,
        }
    }

    fn out_port(&mut self, port: u8, v: u8) {
        match port {
            2 => self.shift_off = v & 7, // shift amount, bits 0-2
            // GOAL.md: "writing port 4 shifts the 16-bit register right by 8
            // and puts the new byte in the high half".
            4 => self.shift_reg = (u16::from(v) << 8) | (self.shift_reg >> 8),
            _ => {} // ports 3/5 sounds, port 6 watchdog: accepted, ignored
        }
    }
}
