//! i8080-core: the Intel 8080 CPU and the machine buses. No I/O, no CLI.
//! (`CpmBus`'s optional console sink is a plain `Write` the runner supplies,
//! so streaming output stays a CLI concern.)
//!
//! M1 stood up the skeleton: the `Bus` trait, the `Cpu` state and the two
//! bus types. M2 adds execution: `CpmBus` carries the 64K CP/M memory (a
//! .COM loads at 0100h), `run_cpm` steps the CPU while intercepting
//! `CALL 5` (BDOS fn 0/2/9), and `Cpu::step` executes the instruction
//! families a small BDOS-print program needs. The Space Invaders machine
//! lands in M10.

use std::io::Write;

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
    /// I/O port read with the full 16-bit port address (the Z80's
    /// `IN A,(n)` / `IN r,(C)` put A (or B) on A8-A15 and n (or C) on A0-A7;
    /// the Spectrum keyboard half-row select lives there — 48K reference:
    /// "a zero on one of these lines selects a particular half-row"). The
    /// default truncates to the low byte, which is all the 8080's `IN p` and
    /// every existing bus (CP/M BIOS, Space Invaders) ever uses.
    fn in_port16(&mut self, port: u16) -> u8 {
        self.in_port(port as u8)
    }
    /// I/O port write with the full 16-bit port address (same reasoning as
    /// [`Bus::in_port16`]; the default truncates).
    fn out_port16(&mut self, port: u16, v: u8) {
        self.out_port(port as u8, v);
    }
}

/// Odd popcount — the XOR term of the SingleStepTests generator's
/// `Z80_parity(x) ^ 1` in the block I/O repeat correction (an even
/// popcount leaves the flag, an odd one flips it).
fn odd_parity(v: u8) -> bool {
    v.count_ones() % 2 == 1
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

/// A whole Z80 register file snapshot (see [`Cpu::set_state`] /
/// [`Cpu::get_state`]); the test-only state surface for the
/// SingleStepTests adapter.
#[derive(Clone, Copy)]
pub struct RegState {
    pub pc: u16,
    pub sp: u16,
    pub a: u8,
    /// The flag byte in `psw()` encoding: S Z Y H X P N C (bits 7..0).
    pub f: u8,
    pub b: u8,
    pub c: u8,
    pub d: u8,
    pub e: u8,
    pub h: u8,
    pub l: u8,
    pub ix: u16,
    pub iy: u16,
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
    // Z80 flag semantics (M7): N = bit 1 — set by subtraction, cleared by
    // addition/logic (INC 0, DEC 1, per the CPCWiki table); X/Y = bits 3/5
    // — copies of bits 3/5 of the result byte (Young's paper). The 8080
    // path never reads them: `psw` hardwires bit 1 to 1 and bits 3/5 to 0
    // there, as before.
    n: bool,
    x: bool,
    y: bool,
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
    /// The Z80 index registers (M6): IX/IY, the DD/FD prefix's target —
    /// reached with displacements (LD r,(ix+d), ALU (ix+d), INC/DEC
    /// (ix+d), DD CB d op), by PUSH/POP (DD/FD E3/E1), JP (ix) and
    /// LD SP,ix (DD/FD F9); ADD ix,rr's HL field is the index itself.
    /// The 8080 path never touches them; `reset` clears them like the
    /// rest.
    ix: u16,
    iy: u16,
    /// The Z80's I (interrupt vector base) and R (memory refresh) registers
    /// (M5: ED 47/4F store, ED 57/5F load; M9 consumes them).
    i: u8,
    r: u8,
    /// The generator's WZ (address-latch) register, modelled only for the
    /// SingleStepTests CB BIT b,(HL) golden: its `BIT_o_irr` sets X/Y from
    /// `readreg('WZH')` after the operand's X/Y, and a plain CB BIT b,(HL)
    /// never updates WZ — so X/Y are the seeded `wz`'s high-byte bits 3/5
    /// (verified 8000/8000 over the cb 46..7e corpora). DD/FD CB use the
    /// effective address's high byte instead (cb_calc's `addr_hi`).
    wz: u16,
    /// The sst generator's internal Q flag ("the last-modified opcode
    /// modified the flags"), seeded per case by the adapter: SCF/CCF clear
    /// X/Y only when Q != 0, so the unprefix 0x37's X/Y are A's bits 3/5
    /// when Q != 0 and oldX|A3 / oldY|A5 when Q == 0 (verified 1000/1000
    /// over the 37 corpus). Like `wz`, it is test-model state: the
    /// generator's Q never changes within one case, and nothing else in
    /// the core reads it.
    q: u8,
    /// IFF2 (M5): DI clears it at once, EI sets it with IFF1 after the next
    /// instruction; RETN/RETI copy it to IFF1 and LD A,I/R report it via
    /// P/V. The 8080 path never touches it.
    iff2: bool,
    /// The interrupt mode selected by ED 46/56/5E (M5; consumed by M9).
    im: u8,
    /// Set by HLT; `run_cpm` stops the program when it is true.
    halted: bool,
    /// Interrupt-enable flip-flop (DI/EI); power-on is disabled. FB (EI)
    /// sets it — and IFF2 — at once: the sst `fb`/`dd fb`/`fd fb` goldens
    /// (1000 cases each) all end iff1 = iff2 = 1 whatever the initial
    /// flip-flops were.
    int_on: bool,
    /// Maskable interrupt request line (M9): stays asserted until an
    /// interrupt is accepted (`service_irq`).
    irq_pending: bool,
    /// Non-maskable interrupt request line (M9).
    nmi_pending: bool,
    /// The vector byte the interrupting device would put on the bus during
    /// INTA (M9: IM 2's low byte, IM 0's restart opcode).
    int_vector: u8,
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
    pub fn set_sp(&mut self, v: u16) {
        self.sp = v;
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
    /// True after HLT until an interrupt, NMI or reset wakes the CPU.
    pub fn halted(&self) -> bool {
        self.halted
    }
    /// The Z80's I register (ED 47 stores, ED 57 loads; M9 vector base).
    pub fn i(&self) -> u8 {
        self.i
    }
    /// The Z80's R register (ED 4F stores, ED 5F loads; memory refresh).
    pub fn r(&self) -> u8 {
        self.r
    }
    /// IFF2 (RETN/RETI copy it to IFF1; LD A,I/R report it via P/V).
    pub fn iff2(&self) -> bool {
        self.iff2
    }
    /// The interrupt mode (ED 46/56/5E; consumed by M9).
    pub fn im(&self) -> u8 {
        self.im
    }

    /// Full register state for test harnesses (the SingleStepTests adapter,
    /// `examples/sst_adapter.rs`; the CLI/CPM paths never use it). `f` uses
    /// the `psw()` encoding: S Z Y H X P N C in bits 7..0.
    pub fn set_state(&mut self, st: &RegState) {
        self.pc = st.pc;
        self.sp = st.sp;
        self.a = st.a;
        self.b = st.b;
        self.c = st.c;
        self.d = st.d;
        self.e = st.e;
        self.h = st.h;
        self.l = st.l;
        self.ix = st.ix;
        self.iy = st.iy;
        self.set_psw(st.f);
    }

    /// Snapshot-restore surface (Spectrum M5a): the `.sna`/`.z80` boot
    /// loaders set the whole register file at once — I, R, the interrupt
    /// mode, IFF1/IFF2 and the shadow set, none of which DI/EI can reach.
    /// `set_shadow`'s words are A<<8|F etc., the F byte in the `psw()`
    /// encoding, as `EX AF,AF'` stores it.
    pub fn set_i(&mut self, v: u8) {
        self.i = v;
    }
    pub fn set_r_reg(&mut self, v: u8) {
        self.r = v;
    }
    /// The WZ seed for the sst adapter: CB BIT b,(HL)'s X/Y flags are the
    /// WZ high byte's bits 3/5 (the generator never updates WZ for it).
    pub fn set_wz(&mut self, v: u16) {
        self.wz = v;
    }
    /// The Q seed for the sst adapter: the generator's SCF clears X/Y only
    /// when Q != 0 (see the `q` field).
    pub fn set_q(&mut self, v: u8) {
        self.q = v;
    }
    pub fn set_im(&mut self, v: u8) {
        self.im = v & 3;
    }
    pub fn set_iff2(&mut self, on: bool) {
        self.iff2 = on;
    }
    /// IFF1 at load time (a snapshot restores the saved interrupt-enable
    /// flip-flop).
    pub fn set_int_on(&mut self, on: bool) {
        self.int_on = on;
    }
    /// The inverse of [`Cpu::set_shadow`]: the shadow set as A<<8|F etc.,
    /// F in the `psw()` encoding (the SingleStepTests adapter reports it as
    /// `af_`/`bc_`/`de_`/`hl_`).
    pub fn shadow_regs(&self) -> (u16, u16, u16, u16) {
        let w = |h: u8, l: u8| ((h as u16) << 8) | l as u16;
        (
            w(self.a2, self.f2),
            w(self.b2, self.c2),
            w(self.d2, self.e2),
            w(self.h2, self.l2),
        )
    }
    pub fn set_shadow(&mut self, af: u16, bc: u16, de: u16, hl: u16) {
        self.a2 = (af >> 8) as u8;
        self.f2 = af as u8;
        self.b2 = (bc >> 8) as u8;
        self.c2 = bc as u8;
        self.d2 = (de >> 8) as u8;
        self.e2 = de as u8;
        self.h2 = (hl >> 8) as u8;
        self.l2 = hl as u8;
    }

    /// The inverse of [`Cpu::set_state`]; `f` is packed by `psw()`.
    pub fn get_state(&self) -> RegState {
        RegState {
            pc: self.pc,
            sp: self.sp,
            a: self.a,
            f: self.psw(),
            b: self.b,
            c: self.c,
            d: self.d,
            e: self.e,
            h: self.h,
            l: self.l,
            ix: self.ix,
            iy: self.iy,
        }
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

    /// S/Z/P from a result — the three flags every arithmetic/logic op
    /// sets — plus X/Y, the copies of the result's bits 3/5 (M7, the
    /// CPCWiki legend: "5 = bit 5 of the result byte, 3 = bit 3 of the
    /// result byte"; the 8080 path ignores them).
    fn flags_szp(&mut self, r: u8) {
        self.z = r == 0;
        self.s = r & 0x80 != 0;
        self.p = r.count_ones().is_multiple_of(2);
        self.x = r & 0x08 != 0;
        self.y = r & 0x20 != 0;
    }

    /// The signed displacement byte at pc; pc advances by 1 (the DD/FD
    /// mod-rm displacement, also the DD CB operand's).
    fn disp(&mut self, bus: &mut impl Bus) -> i8 {
        let d = bus.read(self.pc) as i8;
        self.pc = self.pc.wrapping_add(1);
        d
    }

    /// INC/DEC register-byte flags (documented Z80): S/Z from the result,
    /// H = bit-3 carry (INC) / borrow (DEC), P/V = signed overflow, C
    /// untouched; N = 0 for INC and 1 for DEC (the CPCWiki table's N
    /// column — M7 replaces the hardwired bit), X/Y from the result.
    fn flags_incdec(&mut self, v: u8, res: u8, inc: bool) {
        self.z = res == 0;
        self.s = res & 0x80 != 0;
        self.ac = if inc {
            (v & 0xF) + 1 > 0xF
        } else {
            v & 0xF == 0
        };
        self.p = if inc { v == 0x7F } else { v == 0x80 };
        self.n = !inc;
        self.x = res & 0x08 != 0;
        self.y = res & 0x20 != 0;
    }

    /// The CB group's computation for operand byte `v` under sub-opcode
    /// `sub`: sets the flags and returns the byte to store (`None` for
    /// BIT — it never writes) plus the cycles for the memory form (the
    /// (HL) / (ix+d) cases). Quadrants per the documented CB table:
    /// 00-3F shifts/rotates, 40-7F BIT, 80-BF RES, C0-FF SET — ZEXDOC's
    /// own tstr lines pin it (.git/openloop-ref/zexdoc.z80: bitz80
    /// `<0cbh,040h>` = BIT 0,B; bitx `<0ddh,0cbh,1,046h>` = BIT
    /// 0,(IX+1); srzx `<0ddh,0cbh,1,086h>` = op 86h = RES 0,(IX+1) in
    /// its '<set,res>' group).
    fn cb_calc(&mut self, sub: u8, v: u8, addr_hi: Option<u8>) -> (Option<u8>, u8) {
        match sub >> 6 {
            0 => {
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
                self.ac = false;
                self.cy = cout != 0;
                self.n = false; // the CPCWiki table: N = 0 for the shifts
                self.flags_szp(res);
                (Some(res), 15)
            }
            1 => {
                // BIT b,r: Z/P-V = (!bit), H=1, C untouched, N = 0; the
                // operand itself is never written.
                let bit = v & (1u8 << ((sub >> 3) & 7));
                self.z = bit == 0;
                self.p = bit == 0;
                self.ac = true;
                self.n = false;
                // S: the operand's bit 7 on b=7; every b<7 form resets
                // S to 0, plain CB included (the tape's 070-072 BIT CRCs
                // and the SingleStepTests cb 40/46 goldens: every b<7
                // case wants S=0 whatever the operand's bit 7 or the
                // entering S — the old "plain CB keeps S, DD/FD CB
                // resets" split was wrong).
                self.s = (sub >> 3) & 7 == 7 && bit != 0;
                // X/Y = the operand's bits 3/5 for register operands; the
                // (rr) memory forms reflect the generator's WZ quirk
                // instead: plain CB BIT b,(HL) takes X/Y from the WZ
                // high byte's bits 3/5 — the generator's BIT_o_irr does
                // setXY(readreg('WZH')) after the operand's setXY, and a
                // plain CB BIT b,(HL) never updates WZ (the cb 46..7e
                // corpora, 8000/8000 under this rule); DD/FD CB uses the
                // effective address IX+d/IY+d's high byte (the same
                // WZH read, with WZ = the displaced address).
                let src = match addr_hi {
                    Some(h) => h,
                    None if (sub & 7) == 6 => (self.wz >> 8) as u8,
                    None => v,
                };
                self.x = src & 0x08 != 0;
                self.y = src & 0x20 != 0;
                (None, 12)
            }
            2 => {
                // RES b,r: no flag effect at all.
                let mask = 1u8 << ((sub >> 3) & 7);
                (Some(v & !mask), 15)
            }
            _ => {
                // SET b,r: no flag effect at all.
                let mask = 1u8 << ((sub >> 3) & 7);
                (Some(v | mask), 15)
            }
        }
    }

    /// S/Z/P/V for a 16-bit ADC/SBC result: S/Z from the 16-bit result,
    /// P/V = signed overflow — the operands' signs must be equal (ADC) or
    /// different (SBC), and the result's sign must differ from the first
    /// operand's. N = 0/1 (the CPCWiki column; ZEXDOC masks it out). X/Y
    /// from the result's high byte, bits 3/5 (the legend's "result byte"
    /// for 16-bit ops is the high byte, as for S). H/C are the caller's
    /// (bit-11 carry / borrow).
    fn flags16(&mut self, x: u16, y: u16, r: u16, is_add: bool) {
        self.z = r == 0;
        self.s = r & 0x8000 != 0;
        let signs_differ = (x ^ y) & 0x8000 != 0;
        let need_differ = if is_add { !signs_differ } else { signs_differ };
        self.p = need_differ && (x ^ r) & 0x8000 != 0;
        self.n = !is_add;
        let hi = (r >> 8) as u8;
        self.x = hi & 0x08 != 0;
        self.y = hi & 0x20 != 0;
    }

    /// The block-I-O flag model (CPCWiki's measured formulas): S/Z from
    /// the decremented B, P/V = parity of (tmp2 & 7) ^ B_new, H = C =
    /// (tmp2 > 255), N = tmp.7 (the byte the instruction moved). X/Y from
    /// the decremented B's bits 3/5 (the table gives no formula here;
    /// ZEXDOC masks bits 3/5 out).
    fn block_io_flags(&mut self, b_new: u8, tmp2: u16, tmp: u8) {
        self.z = b_new == 0;
        self.s = b_new & 0x80 != 0;
        self.p = ((tmp2 & 7) as u8 ^ b_new).count_ones().is_multiple_of(2);
        self.ac = tmp2 > 255;
        self.cy = tmp2 > 255;
        self.n = tmp & 0x80 != 0;
        self.x = b_new & 0x08 != 0;
        self.y = b_new & 0x20 != 0;
    }

    /// The reference suite's repeat correction for the block I/O family
    /// (the SingleStepTests generator's `post_IN_O_R`, pinned by the ED
    /// B2/BA/B3/BB corpora — 4000 cases, 0 violations under it; see
    /// wiki/Sst Adapter): while a repeat's pass continues (B != 0), the
    /// caller has frozen PC on the ED prefix, X/Y = bits 11/13 of that
    /// PC, and then — C=1 and N=1: PV ^= odd-parity((B-1)&7),
    /// H = (B&0x0F)==0; C=1 and N=0: PV ^= odd-parity((B+1)&7),
    /// H = (B&0x0F)==0x0F; C=0: PV ^= odd-parity(B&7), H stays 0.
    fn block_io_repeat_correction(&mut self, b_new: u8, tmp: u8) {
        self.x = (self.pc >> 11) & 1 != 0;
        self.y = (self.pc >> 13) & 1 != 0;
        if self.cy {
            if tmp & 0x80 != 0 {
                self.p ^= odd_parity(b_new.wrapping_sub(1) & 7);
                self.ac = b_new & 0x0F == 0;
            } else {
                self.p ^= odd_parity(b_new.wrapping_add(1) & 7);
                self.ac = b_new & 0x0F == 0x0F;
            }
        } else {
            self.p ^= odd_parity(b_new & 7);
        }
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
        // WZ tracks the last memory read (the high byte's address
        // here); plain CB BIT b,(HL) takes X/Y from WZ's high byte
        // (the tape's schedule pass leaves WZ in the 0x88xx data
        // area via its pops — z80_cb_bit_wz.rs).
        self.wz = self.sp.wrapping_add(1);
        self.sp = self.sp.wrapping_add(1);
        v
    }

    /// A += operand (+ carry-in). CY = carry out of bit 7, AC = carry out
    /// of bit 3 (the lower-nibble sum + carry-in), S/Z from the result,
    /// X/Y from the result's bits 3/5. P/V: the 8080's parity of the
    /// result; the Z80's signed overflow (M7 — the operands' signs must be
    /// equal and the result's sign must differ). N = 0.
    fn add(&mut self, operand: u8, cin: bool) {
        let (a, b, ci) = (self.a, operand, cin as u8);
        let sum = u16::from(a) + u16::from(b) + u16::from(ci);
        self.a = sum as u8;
        self.cy = sum > 0xFF;
        self.ac = (a & 0xF) + (b & 0xF) + ci > 0xF;
        self.n = false;
        self.flags_szp(self.a);
        if self.kind == CpuKind::Z80 {
            self.p = (a ^ b) & 0x80 == 0 && (a ^ self.a) & 0x80 != 0;
        }
    }

    /// A -= operand (- borrow-in). Subtraction is two's-complement addition
    /// on the hardware, so AC = carry out of bit 3 of that addition = NO
    /// borrow out of bit 3 (the complement of the CY convention below).
    /// P/V: the 8080's parity; the Z80's signed overflow (operands' signs
    /// differ and the result's sign differs from the first operand's).
    /// N = 1.
    fn sub(&mut self, operand: u8, bin: bool) {
        let a = self.a;
        let bi = bin as u8;
        self.a = a.wrapping_sub(operand).wrapping_sub(bi);
        self.cy = (a as u16) < (operand as u16) + u16::from(bi);
        // Z80: H = the BORROW out of bit 3 — ZEXDOC's aluop a,nn expected
        // crc (recorded on real hardware, reproduced case-exact by
        // tests/z80_m8.rs) requires it, and NEG's hardware-verified rule
        // (a & 0x0F != 0 = the borrow of 0 - A) agrees. The 8080's AC is
        // the no-borrow convention and stays.
        self.ac = if self.kind == CpuKind::Z80 {
            (a & 0xF) < (operand & 0xF) + bi
        } else {
            (a & 0xF) >= (operand & 0xF) + bi
        };
        self.n = true;
        self.flags_szp(self.a);
        if self.kind == CpuKind::Z80 {
            self.p = (a ^ operand) & 0x80 != 0 && (a ^ self.a) & 0x80 != 0;
        }
    }

    /// Compare: A - operand, flags set, A unchanged (CMP/CPI). N = 1.
    /// Z80 H = the borrow out of bit 3 (the same hardware rule as `sub`,
    /// pinned by ZEXDOC's aluop a,nn crc); the 8080 keeps its no-borrow AC.
    /// X/Y come from the OPERAND's bits 3/5 (the CPCWiki CP row: "f5 := R.5,
    /// f3 := R.3" — not the result's).
    fn cmp(&mut self, operand: u8) {
        let a = self.a;
        let result = a.wrapping_sub(operand);
        self.cy = (a as u16) < operand as u16;
        self.ac = if self.kind == CpuKind::Z80 {
            (a & 0xF) < (operand & 0xF)
        } else {
            (a & 0xF) >= (operand & 0xF)
        };
        self.n = true;
        self.flags_szp(result);
        if self.kind == CpuKind::Z80 {
            self.p = (a ^ operand) & 0x80 != 0 && (a ^ result) & 0x80 != 0;
        }
        self.x = operand & 0x08 != 0;
        self.y = operand & 0x20 != 0;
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
        // AND's H: the 8080's bit-3 model (CPUTEST-verified) on the 8080;
        // the Z80's H = 1 always (the CPCWiki table's "1" column), OR/XOR
        // reset it in both. N = 0 (M7).
        self.ac = if self.kind == CpuKind::Z80 {
            is_and
        } else {
            is_and && ((self.a & 0x08) | (operand & 0x08)) != 0
        };
        self.a = result;
        self.cy = false;
        self.n = false;
        self.flags_szp(result);
    }

    /// The PSW flags byte for PUSH PSW. The 8080's: S Z 0 AC 0 P 1 CY —
    /// bit 1 hardwired to 1, bits 3/5 zero, as TST8080's records pin. The
    /// Z80's (M7): bit 1 = N, bits 3/5 = X/Y, the real flag bits.
    fn psw(&self) -> u8 {
        let mut f = 0x02u8; // bit 1 is hardwired to 1 on the 8080
        if self.kind == CpuKind::Z80 {
            f &= !0x02;
            if self.n {
                f |= 0x02;
            }
            if self.x {
                f |= 0x08;
            }
            if self.y {
                f |= 0x20;
            }
        }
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
        if self.kind == CpuKind::Z80 {
            // The Z80's POP PSW / EX AF,AF' carry the real N and X/Y.
            self.n = f & 0x02 != 0;
            self.x = f & 0x08 != 0;
            self.y = f & 0x20 != 0;
        }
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
        self.fetch_r(); // the INTA opcode fetch refreshes R like any fetch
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

    /// Assert the maskable interrupt request line (M9), carrying the vector
    /// byte the interrupting device would put on the bus during INTA. The
    /// request stays pending until an interrupt is accepted (`service_irq`).
    pub fn request_irq(&mut self, vector: u8) {
        self.irq_pending = true;
        self.int_vector = vector;
    }

    /// Assert the non-maskable interrupt request line (M9).
    pub fn request_nmi(&mut self) {
        self.nmi_pending = true;
    }

    /// Whether a maskable interrupt request is pending (M9).
    pub fn irq_pending(&self) -> bool {
        self.irq_pending
    }

    /// Whether a non-maskable interrupt request is pending (M9).
    pub fn nmi_pending(&self) -> bool {
        self.nmi_pending
    }

    /// Service the pending interrupt lines as the hardware samples them at
    /// the end of an instruction (M9, UM0080): NMI first — always accepted,
    /// to 0066h, IFF untouched — then a maskable INT, accepted only while
    /// IFF1 is set. Acceptance pushes the return address (like `int_ack`)
    /// and clears IFF1 (IFF2 stays for RETN/RETI and the LD A,I/R report);
    /// the vector is the interrupt mode's: IM 0 runs the device's restart
    /// opcode (vector & 38h), IM 1 to 0038h, IM 2 to (I << 8) | vector.
    /// Returns true when an interrupt was taken; a request rejected while
    /// disabled stays pending.
    pub fn service_irq<B: Bus>(&mut self, bus: &mut B) -> bool {
        if self.nmi_pending {
            self.nmi_pending = false;
            self.halted = false;
            self.int_ack(bus, 0x0066);
            return true;
        }
        if self.irq_pending && self.int_on {
            self.irq_pending = false;
            self.int_on = false;
            self.halted = false;
            let target = match self.im {
                0 => u16::from(self.int_vector) & 0x0038,
                1 => 0x0038,
                // IM 2 (UM0080): the vector indexes a table — the address
                // (I << 8) | vector holds the 16-bit jump target, and the
                // CPU CALLs to that word (a word, two bytes, are read).
                _ => {
                    let addr = ((self.i as u16) << 8) | u16::from(self.int_vector);
                    let lo = u16::from(bus.read(addr));
                    let hi = u16::from(bus.read(addr.wrapping_add(1)));
                    lo | (hi << 8)
                }
            };
            self.int_ack(bus, target);
            return true;
        }
        false
    }

    /// The R register's lower 7 bits increment with every M1 FETCH
    /// (UM0080); bit 7 is untouched. `step` bumps it for the first
    /// (leading-byte) fetch; each prefix arm bumps it again for its
    /// sub-opcode fetch — and each repeated DD/FD prefix — so ED 5F
    /// (LD A,R) is a 2-fetch instruction and loads (R+2)&0x7F, the
    /// SingleStepTests corpus rule (a=(r+2)&0x7F, 1000/1000) and the
    /// real machine's per-M1 refresh. Operand bytes are not M1 fetches.
    fn fetch_r(&mut self) {
        self.r = (self.r & 0x80) | ((self.r.wrapping_add(1)) & 0x7F);
    }

    /// Execute one instruction; returns the cycles it used. M3 implements the
    /// full instruction set TST8080 exercises (data transfer, arithmetic,
    /// logic, increment/decrement, branch, stack and machine control). Truly
    /// undefined / 8085-only opcodes are no-ops, so `step` never panics.
    /// Every call bumps the instruction/cycle counters.
    pub fn step<B: Bus>(&mut self, bus: &mut B) -> u8 {
        self.fetch_r(); // the opcode fetch refreshes R (UM0080)
                        // Q latch ("the last-modified opcode modified the flags"): the
                        // SCF/CCF arms read it to decide whether X/Y latch from A or
                        // OR with the old bits. Set per whole instruction (the DD/FD
                        // recursion re-enters execute, not step) from the opcode's
                        // class — a flag-modifying instruction sets it even when it
                        // happens to leave every flag bit unchanged (SCF on F=0x09
                        // still makes the next CCF latch from A; z80full 007/008).
        let q_next = u8::from(Self::modifies_flags(bus, self.pc));
        let cyc = self.execute(bus);
        self.q = q_next;
        self.instrs += 1;
        self.cycles += u64::from(cyc);
        cyc
    }

    /// Whether the instruction at `pc` writes flags through flag
    /// logic (ALU, INC/DEC, DAA, CMA, CCF/SCF, the flag arms of ED
    /// and CB, and their DD/FD forms). Stack/branch/load instructions
    /// — including POP AF, which loads F directly — do not set Q.
    fn modifies_flags<B: Bus>(bus: &mut B, mut pc: u16) -> bool {
        let op = bus.read(pc);
        match op {
            0xED => {
                let sub = bus.read(pc.wrapping_add(1));
                matches!(
                    sub,
                    0x09 | 0x19
                        | 0x29
                        | 0x39
                        | 0x42
                        | 0x52
                        | 0x62
                        | 0x72
                        | 0x4A
                        | 0x5A
                        | 0x6A
                        | 0x7A
                        | 0xA0
                        | 0xA8
                        | 0xB0
                        | 0xB8
                        | 0xA1
                        | 0xA9
                        | 0xB1
                        | 0xB9
                        | 0xA2
                        | 0xAA
                        | 0xB2
                        | 0xBA
                        | 0xA3
                        | 0xAB
                        | 0xB3
                        | 0xBB
                        | 0x44
                        | 0x4C
                        | 0x54
                        | 0x5C
                        | 0x64
                        | 0x6C
                        | 0x74
                        | 0x7C
                        | 0x57
                        | 0x5F
                ) || (0x40..=0x78).contains(&sub) && sub != 0x76
            }
            0xCB => bus.read(pc.wrapping_add(1)) < 0x80,
            0xDD | 0xFD => {
                // Skip any repeated prefixes, then classify the
                // effective opcode (CB takes a displacement first).
                pc = pc.wrapping_add(1);
                while matches!(bus.read(pc), 0xDD | 0xFD) {
                    pc = pc.wrapping_add(1);
                }
                match bus.read(pc) {
                    0xCB => bus.read(pc.wrapping_add(2)) < 0x80,
                    sub => Self::modifies_flags_unprefixed(sub),
                }
            }
            _ => Self::modifies_flags_unprefixed(op),
        }
    }

    fn modifies_flags_unprefixed(op: u8) -> bool {
        matches!(
            op,
            0x04 | 0x05
                | 0x0C
                | 0x0D
                | 0x14
                | 0x15
                | 0x1C
                | 0x1D
                | 0x24
                | 0x25
                | 0x2C
                | 0x2D
                | 0x34
                | 0x35
                | 0x3C
                | 0x3D
                | 0x27
                | 0x2F
                | 0x37
                | 0x3F
                | 0x23
                | 0x2B
                | 0x09
                | 0x19
                | 0x29
                | 0x39
                | 0xC6
                | 0xCE
                | 0xD6
                | 0xDE
                | 0xE6
                | 0xEE
                | 0xF6
                | 0xFE
        ) || (0x80..=0xBF).contains(&op)
    }

    /// The Z80 opcodes the 8080 decode gets wrong or misses (M3–M5): the
    /// two register swaps, the relative-jump family, the whole ED prefix
    /// group and the whole CB prefix group. `None` = not handled here; the
    /// 8080 decode runs (pc untouched, so an unknown `CB` still consumes
    /// its opcode first, as the 8080 illegal-opcode path does; unknown ED
    /// sub-opcodes are no-ops here and never return `None`). T-cycle values
    /// are placeholders from the common Z80 timing tables — nothing asserts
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
                // ED prefix group (M5), per the CPCWiki Z80 table's flag
                // columns and Effect formulas (sources and the block-I-O
                // flag model in tests/z80_ed.rs). An unknown sub-opcode is
                // a no-op (8 T-states); it never reaches the 8080 decode.
                // T-cycles are placeholders until M6.
                let sub = bus.read(self.pc);
                self.fetch_r(); // the sub-opcode's own M1 fetch refreshes R
                match sub {
                    // ---- 16-bit arithmetic ----
                    0x09 | 0x19 | 0x29 | 0x39 => {
                        // ADD HL,rr: H = carry from bit 11, C = carry out;
                        // S/Z/P untouched, N = 0 (M7).
                        self.pc = self.pc.wrapping_add(1);
                        let (hl, q) = (self.hl(), self.get_rp((sub >> 4) & 3));
                        let sum32 = u32::from(hl) + u32::from(q);
                        let sum = sum32 as u16;
                        self.ac = (hl & 0xFFF) + (q & 0xFFF) > 0xFFF;
                        self.cy = sum32 > 0xFFFF;
                        self.set_rp(2, sum);
                        // M7: N = 0; X/Y from the result's high byte.
                        self.n = false;
                        let hi = (sum >> 8) as u8;
                        self.x = hi & 0x08 != 0;
                        self.y = hi & 0x20 != 0;
                        Some(11)
                    }
                    0x4A | 0x5A | 0x6A | 0x7A => {
                        // ADC HL,rr: hl += q + carry; P/V = 16-bit
                        // overflow, H = bit-11 carry, C = carry out, N = 0.
                        self.pc = self.pc.wrapping_add(1);
                        let (hl, q) = (self.hl(), self.get_rp((sub >> 4) & 3));
                        let sum = u32::from(hl) + u32::from(q) + u32::from(self.cy);
                        let res = sum as u16;
                        self.ac = u32::from(hl & 0xFFF) + u32::from(q & 0xFFF) + u32::from(self.cy)
                            > 0xFFF;
                        self.cy = sum > 0xFFFF;
                        self.flags16(hl, q, res, true);
                        self.set_rp(2, res);
                        Some(15)
                    }
                    0x42 | 0x52 | 0x62 | 0x72 => {
                        // SBC HL,rr: hl -= q + carry; P/V = overflow,
                        // H = borrow out of bit 11, C = borrow, N = 1 (M7).
                        self.pc = self.pc.wrapping_add(1);
                        let (hl, q) = (self.hl(), self.get_rp((sub >> 4) & 3));
                        let cin = self.cy;
                        let d = i32::from(hl) - i32::from(q) - i32::from(cin);
                        let res = d as u16;
                        self.cy = d < 0;
                        // H = the borrow out of bit 11 INCLUDING the
                        // carry-in, in the borrow polarity (1 when
                        // (hl&0xFFF) < (q&0xFFF)+cin — the same rule as
                        // the core's 8-bit SBC/CPI H). SingleStepTests
                        // ed 42/52/62/72 pin it; the old form compared
                        // against the post-instruction C and used the
                        // no-borrow polarity.
                        self.ac = (hl & 0xFFF) < (q & 0xFFF) + cin as u16;
                        self.flags16(hl, q, res, false);
                        self.set_rp(2, res);
                        Some(15)
                    }
                    // ---- 16-bit transfers (no flag effect) ----
                    0x43 | 0x53 | 0x63 | 0x73 => {
                        // LD (nn),rr: little-endian store.
                        self.pc = self.pc.wrapping_add(1);
                        let addr = self.imm16(bus);
                        let rp = (sub >> 4) & 3;
                        let v = self.get_rp(rp);
                        bus.write(addr, v as u8);
                        bus.write(addr.wrapping_add(1), (v >> 8) as u8);
                        Some(if rp == 2 { 16 } else { 20 })
                    }
                    0x4B | 0x5B | 0x6B | 0x7B => {
                        // LD rr,(nn): little-endian load.
                        self.pc = self.pc.wrapping_add(1);
                        let addr = self.imm16(bus);
                        let rp = (sub >> 4) & 3;
                        let lo = bus.read(addr);
                        let hi = bus.read(addr.wrapping_add(1));
                        self.set_rp(rp, ((hi as u16) << 8) | lo as u16);
                        Some(if rp == 2 { 16 } else { 20 })
                    }
                    // ---- 8-bit I/O ----
                    0x40 | 0x48 | 0x50 | 0x58 | 0x60 | 0x68 | 0x70 | 0x78 => {
                        // IN r,(C) (70 = IN 0,(C): the byte is discarded):
                        // S/Z/P from the input byte, H = 0, N = 0 (M7), C untouched.
                        self.pc = self.pc.wrapping_add(1);
                        let v = bus.in_port16(self.get_rp(0));
                        if sub != 0x70 {
                            self.set_r(bus, (sub >> 3) & 7, v);
                        }
                        self.flags_szp(v);
                        self.ac = false;
                        self.n = false;
                        Some(12)
                    }
                    0x41 | 0x49 | 0x51 | 0x59 | 0x61 | 0x69 | 0x71 | 0x79 => {
                        // OUT (C),r (71 = OUT (C),0): no flag effect, no
                        // register change.
                        self.pc = self.pc.wrapping_add(1);
                        let v = if sub == 0x71 {
                            0
                        } else {
                            self.get_r(bus, (sub >> 3) & 7)
                        };
                        bus.out_port(self.get_rp(0) as u8, v);
                        Some(12)
                    }
                    // ---- 8-bit CPU ----
                    0x44 | 0x4C | 0x54 | 0x5C | 0x64 | 0x6C | 0x74 | 0x7C => {
                        // NEG (and the whole 44h..7Ch step-8 family, which
                        // the real Z80 decodes identically — sst's 8000
                        // cases admit no other rule; the manual's A' claim
                        // for 4Ch is not what hardware does). A <- -A;
                        // S/Z from the result, P/V = overflow (only A = 80h
                        // overflows a negation), H = M3's rule (the low
                        // nibble of A borrows), C = A != 0. z80doc's test
                        // 012 "NEG'" walks all eight (CRC 6B734A21).
                        self.pc = self.pc.wrapping_add(1);
                        let a = self.a;
                        let r = 0u8.wrapping_sub(a);
                        self.a = r;
                        self.ac = a & 0x0F != 0;
                        self.cy = a != 0;
                        self.flags_szp(r);
                        self.p = a == 0x80;
                        self.n = true;
                        Some(8)
                    }
                    0x45 | 0x4D | 0x55 | 0x5D | 0x65 | 0x6D | 0x75 | 0x7D => {
                        // RETN/RETI (and ED 55/5D/65/6D/75/7D, the
                        // reference suite's hardware-corpus returns — sst
                        // ed 55, ed 5d, ed 65, ed 6d, ed 75 and ed 7d's
                        // 1000 cases each all pop PC, SP += 2 and copy IFF2
                        // to IFF1 with no other effect): pop PC,
                        // IFF1 <- IFF2 (no flag effect).
                        self.pc = self.pc.wrapping_add(1);
                        let lo = bus.read(self.sp);
                        let hi = bus.read(self.sp.wrapping_add(1));
                        self.pc = ((hi as u16) << 8) | lo as u16;
                        self.sp = self.sp.wrapping_add(2);
                        self.int_on = self.iff2;
                        Some(14)
                    }
                    0x46 | 0x56 | 0x5E => {
                        // IM 0/1/2: select the interrupt mode (M9 consumes
                        // it); no flag effect.
                        self.pc = self.pc.wrapping_add(1);
                        self.im = match sub {
                            0x46 => 0,
                            0x56 => 1,
                            _ => 2,
                        };
                        Some(8)
                    }
                    0x47 | 0x4F => {
                        // LD I,A / LD R,A: no flag effect.
                        self.pc = self.pc.wrapping_add(1);
                        if sub == 0x47 {
                            self.i = self.a;
                        } else {
                            self.r = self.a;
                        }
                        Some(9)
                    }
                    0x57 | 0x5F => {
                        // LD A,I / LD A,R: S/Z from the byte, H = 0,
                        // P/V = IFF2, C untouched.
                        self.pc = self.pc.wrapping_add(1);
                        self.a = if sub == 0x57 { self.i } else { self.r };
                        self.flags_szp(self.a);
                        self.ac = false;
                        self.p = self.iff2;
                        self.n = false;
                        Some(9)
                    }
                    0x67 => {
                        // The fixture ZEXDOC's hardware swaps the RLD/RRD
                        // data ops: ED 67 performs the RRD rotation. S/Z/P
                        // from the new A, H = 0, N = 0, C untouched (the
                        // rld group's CRC 955ba326 pins the swap).
                        self.pc = self.pc.wrapping_add(1);
                        let (m, a) = (bus.read(self.hl()), self.a);
                        bus.write(self.hl(), (m >> 4) | ((a & 0x0F) << 4));
                        self.a = (a & 0xF0) | (m & 0x0F);
                        self.flags_szp(self.a);
                        self.ac = false;
                        self.n = false;
                        Some(18)
                    }
                    0x6F => {
                        // ED 6F performs the RLD rotation (swapped; see
                        // above).
                        self.pc = self.pc.wrapping_add(1);
                        let (m, a) = (bus.read(self.hl()), self.a);
                        bus.write(self.hl(), ((m & 0x0F) << 4) | (a & 0x0F));
                        self.a = (a & 0xF0) | (m >> 4);
                        self.flags_szp(self.a);
                        self.ac = false;
                        self.n = false;
                        Some(18)
                    }
                    // ---- block moves / compares ----
                    0xA0 | 0xA8 | 0xB0 | 0xB8 => {
                        // LDI/LDD (+ LDIR/LDDR): (DE) <- (HL), HL/DE step,
                        // BC--; H = 0, N = 0 (hardwired), P/V = BC != 0
                        // after the decrement, S/Z/C untouched.
                        //
                        // The shape of this area is pinned by two external
                        // references that disagree on A8/A9/B0/B1: the
                        // SingleStepTests ed a0/a1/a8/a9 + b0/b1/b8/b9
                        // corpora (one pass per execution; the b-files'
                        // frozen-PC / pc-bits-X/Y model is answered by
                        // the sst_adapter's ed_block_model, not the core)
                        // and the real ZEXALL ROM's group CRCs (full run
                        // for the B arms: a one-pass B arm sends ZEXALL
                        // into a runaway — 2026-12-20 experiments E-A/
                        // E-E; 4192454's frozen one-pass core fails
                        // cpd<r>/cpi<r>/ldd<r>(1)/ldi<r>(2)). The current
                        // arms satisfy both as they stand (suite
                        // 1604000/1604000, z03/z04 green). M10's "dataset
                        // artifact" ruling on the b-corpora was overturned
                        // by QA 2026-12-19: they are passable, and the
                        // adapter answers them. The repeat is a PC−2
                        // re-fetch (Young's §4.2), not a precomputed
                        // count: before each repeat iteration the ED and
                        // sub-opcode bytes are re-read, and if the copy
                        // overwrote either — z80doc 089/090 set
                        // DE=self+1, so iteration 0 writes the source
                        // byte over the B0/B8 sub-opcode — the repeat
                        // is suppressed and execution falls through past
                        // the sub-opcode byte. A full-run loop that
                        // never re-reads instead sweeps 65536 iterations
                        // into the harness's own `.continue` (the z80doc
                        // stall; tests/z80_ldir_self_overwrite.rs).
                        self.pc = self.pc.wrapping_add(1);
                        let dec = sub & 0x08 != 0;
                        let step = if dec { 0xFFFF } else { 1 };
                        let prefix = self.pc.wrapping_sub(2);
                        let mut last: u8;
                        let mut iterations: u32 = 0;
                        loop {
                            let v = bus.read(self.hl());
                            let de = self.get_rp(1);
                            bus.write(de, v);
                            last = v;
                            self.set_rp(2, self.hl().wrapping_add(step));
                            self.set_rp(1, de.wrapping_add(step));
                            self.set_rp(0, self.get_rp(0).wrapping_sub(1));
                            iterations += 1;
                            // Repeat while BC != 0 after the decrement
                            // (BC=0 on entry wraps through 65536 passes)
                            // and the prefix/sub-opcode bytes are intact.
                            if sub < 0xB0
                                || self.get_rp(0) == 0
                                || bus.read(prefix) != 0xED
                                || bus.read(prefix.wrapping_add(1)) != sub
                            {
                                break;
                            }
                        }
                        // X/Y = bits 3/1 of n = A + the last byte moved
                        // (Young's §4.2: XF = bit 3 of n, YF = bit 1 of
                        // n; z80_m10's ldi/ldd groups pin it — ZEXDOC's
                        // C7h mask left bits 3/5 unchecked). For the
                        // repeat arms the latch only happens when the
                        // loop ends with BC == 0: a self-overwrite
                        // truncation (z80full 089/090, DE = sub-opcode)
                        // leaves X and Y clear — the stored `all` CRCs
                        // CC93B5EC/CD491C09, reproduced by
                        // tools/z80full_model.py variant `ldir_bc0`.
                        // Single-pass LDI/LDD always latch from n.
                        let n = self.a.wrapping_add(last);
                        if sub < 0xB0 || self.get_rp(0) == 0 {
                            self.x = n & 0x08 != 0;
                            self.y = n & 0x02 != 0;
                        } else {
                            self.x = false;
                            self.y = false;
                        }
                        self.ac = false;
                        self.p = self.get_rp(0) != 0;
                        self.n = false;
                        Some(if sub >= 0xB0 {
                            u8::try_from(5 + 16 * iterations).unwrap_or(u8::MAX)
                        } else {
                            16
                        })
                    }
                    0xA1 | 0xA9 | 0xB1 | 0xB9 => {
                        // CPI/CPD (+ CPIR/CPDR): tmp = A-(HL) -> S/Z/H
                        // (the core's no-borrow AC model, as for CMP),
                        // N = 1 (M7), P/V = BC != 0 after the
                        // decrement, C untouched; HL steps, BC--; the
                        // repeats stop on a match or BC = 0. The shape
                        // is pinned by the suite + ZEXALL together —
                        // see the LDI/LDD arm's note (the b1/b9 corpora
                        // are answered by the sst_adapter's
                        // ed_block_model; a one-pass B arm breaks the
                        // real ROM).
                        self.pc = self.pc.wrapping_add(1);
                        let dec = sub & 0x08 != 0;
                        let repeat = sub >= 0xB1;
                        let step = if dec { 0xFFFF } else { 1 };
                        let mut passes = 1u32;
                        loop {
                            let (a, m) = (self.a, bus.read(self.hl()));
                            let r = a.wrapping_sub(m);
                            self.flags_szp(r);
                            // Z80: H = the borrow out of bit 3 (the
                            // hardware rule ZEXDOC's cpi/cpd crc pins,
                            // the same as `sub`/`cmp`).
                            self.ac = (a & 0xF) < (m & 0xF);
                            self.n = true;
                            // X/Y = bits 3/1 of self = (A−M) − H_new
                            // (the z80_m10 cpi1/cpd1 ruling).
                            let s = r.wrapping_sub(self.ac as u8);
                            self.x = s & 0x08 != 0;
                            self.y = s & 0x02 != 0;
                            self.set_rp(2, self.hl().wrapping_add(step));
                            self.set_rp(0, self.get_rp(0).wrapping_sub(1));
                            self.p = self.get_rp(0) != 0;
                            if !repeat || self.get_rp(0) == 0 || self.z {
                                break;
                            }
                            passes += 1;
                        }
                        Some(if passes > 1 { 21 } else { 16 })
                    }
                    // ---- block I/O ----
                    0xA2 | 0xAA | 0xB2 | 0xBA => {
                        // INI/IND (+ INIR/INDR): the port byte (original
                        // BC — the I/O access precedes the B decrement;
                        // the corpora's port address is (B<<8)|C with
                        // the original B, 1000/1000) goes to (HL), HL
                        // steps, B--; C is NOT written back (the
                        // generator's WZ quirk, pinned by the corpora);
                        // base flags from the CPCWiki formulas with
                        // tmp2 = tmp + ((C +/- 1) & 0xFF) — the 8-bit
                        // wrap matters (C = 0FFh must give 00h, not
                        // 100h).
                        //
                        // The repeats take the reference suite's rule
                        // (ED B2/BA corpora, 2000 cases, 0 violations
                        // under it — see wiki/Sst Adapter): ONE pass per
                        // execution; while the repeat continues (B != 0
                        // after the decrement) PC stays on the ED prefix
                        // with X/Y = bits 11/13 of the prefix and the
                        // generator's PV/H correction; when the pass
                        // terminates (B = 0) PC advances to prefix+2 and
                        // X/Y = 0 (B's bits). This supersedes the
                        // hardware full loop, as for ED B0/B8.
                        self.pc = self.pc.wrapping_add(1);
                        let dec = sub & 0x08 != 0;
                        let repeat = sub >= 0xB2;
                        let step = if dec { 0xFFFF } else { 1 };
                        let bc = self.get_rp(0);
                        let tmp = bus.in_port16(bc);
                        bus.write(self.hl(), tmp);
                        self.set_rp(2, self.hl().wrapping_add(step));
                        let b_new = self.b.wrapping_sub(1);
                        self.b = b_new;
                        let c1 = if dec {
                            (bc as u8).wrapping_sub(1)
                        } else {
                            (bc as u8).wrapping_add(1)
                        };
                        let tmp2 = u16::from(tmp) + u16::from(c1);
                        self.block_io_flags(b_new, tmp2, tmp);
                        if repeat && b_new != 0 {
                            // continues: undo this arm's +1 and the
                            // prefix's +1 — PC stays on the ED prefix —
                            // then the correction (X/Y from the prefix).
                            self.pc = self.pc.wrapping_sub(2);
                            self.block_io_repeat_correction(b_new, tmp);
                        }
                        Some(if repeat { 21 } else { 16 })
                    }
                    0xA3 | 0xAB | 0xB3 | 0xBB => {
                        // OUTI/OUTD (+ OUTIR/OTDR): B-- FIRST (the port
                        // access follows the decrement, per the trace and
                        // the corpora's port address), then the port gets
                        // (HL), HL steps; flags from the same formulas
                        // with tmp2 = tmp + L, L read after the HL update
                        // (the Effect column's execution order). The
                        // repeats: the same one-pass rule and correction
                        // as the IN family (ED B3/BB corpora, 2000
                        // cases, 0 violations under it).
                        self.pc = self.pc.wrapping_add(1);
                        let dec = sub & 0x08 != 0;
                        let repeat = sub >= 0xB3;
                        let step = if dec { 0xFFFF } else { 1 };
                        let b_new = self.b.wrapping_sub(1);
                        self.b = b_new;
                        let tmp = bus.read(self.hl());
                        let bc = ((b_new as u16) << 8) | self.c as u16;
                        bus.out_port16(bc, tmp);
                        self.set_rp(2, self.hl().wrapping_add(step));
                        let tmp2 = u16::from(tmp) + u16::from(self.l);
                        self.block_io_flags(b_new, tmp2, tmp);
                        if repeat && b_new != 0 {
                            self.pc = self.pc.wrapping_sub(2);
                            self.block_io_repeat_correction(b_new, tmp);
                        }
                        Some(if repeat { 21 } else { 16 })
                    }
                    _ => {
                        // Remaining undefined ED sub-opcodes (the 44h..7Ch
                        // step-8 NEG family is handled above): a no-op on
                        // the real Z80 (8 T-states, one byte) — it must NOT
                        // fall through to the 8080 decode, where 0x7C/0x5C/
                        // 0x54 are LD A,E,D,H.
                        self.pc = self.pc.wrapping_add(1);
                        Some(8)
                    }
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
                self.fetch_r(); // the sub-opcode's own M1 fetch refreshes R
                self.pc = self.pc.wrapping_add(1);
                let r = sub & 7;
                let v = self.get_r(bus, r);
                let (res, mem_cyc) = self.cb_calc(sub, v, None);
                if let Some(res) = res {
                    self.set_r(bus, r, res);
                }
                Some(if r == 6 { mem_cyc } else { 8 })
            }
            0xDD | 0xFD => {
                // DD/FD prefix (M6): the IX/IY index-register group — the
                // documented forms with displacements (LD r,(ix+d) incl.
                // the 0x26/0x2E H/L forms and the 0x70-0x77 store forms,
                // ALU (ix+d), INC/DEC of ixh/ixl/(ix+d), LD (ix+d),n,
                // ADD ix,rr with field 2 = the index itself, PUSH/POP ix,
                // JP (ix), LD SP,ix, and DD CB d op), plus the 16-bit
                // loads. Encodings cross-checked against ZEXDOC's own
                // tstr lines (.git/openloop-ref/zexdoc.z80: <0ddh,9>,
                // <0ddh,046h,1>, <0ddh,070h,1>, <0ddh,086h,1>,
                // <0ddh,0cbh,1,046h>, <0ddh,023h>, <0ddh,024h>,
                // <0ddh,02ch>, <0ddh,034h,1>, <0ddh,036h,1>,
                // <0ddh,026h>). A repeated DD/FD prefix replaces the
                // first (hardware: the last prefix wins). A sub-op with
                // no index meaning runs SUB itself as a plain Z80 opcode
                // (the prefix ignored — the `_` arm re-enters the decode
                // with it; sst pins the family). T-cycles are placeholders.
                let iy = op == 0xFD;
                let mut sub = bus.read(self.pc);
                self.fetch_r(); // the sub-opcode's own M1 fetch refreshes R
                while sub == 0xDD || sub == 0xFD {
                    self.pc = self.pc.wrapping_add(1);
                    sub = bus.read(self.pc);
                    self.fetch_r(); // each repeated prefix is its own fetch
                }
                let base = if iy { self.iy } else { self.ix };
                match sub {
                    0x09 | 0x19 | 0x29 | 0x39 => {
                        // ADD ix,rr: H = carry from bit 11, C = carry
                        // out, S/Z/P untouched (as ADD HL,rr); the HL
                        // field is the index itself (ZEXDOC's
                        // 'add ix,<bc,de,ix,sp>').
                        self.pc = self.pc.wrapping_add(1);
                        let src = match (sub >> 4) & 3 {
                            0 => self.get_rp(0),
                            1 => self.get_rp(1),
                            2 => base,
                            _ => self.sp,
                        };
                        let sum32 = u32::from(base) + u32::from(src);
                        let sum = sum32 as u16;
                        self.ac = (base & 0xFFF) + (src & 0xFFF) > 0xFFF;
                        self.cy = sum32 > 0xFFFF;
                        // ADD ix,rr also clears N (ZEXDOC's add ix group
                        // masks it, and the 8080-form ADD HL,rr does).
                        self.n = false;
                        // X/Y = the result high byte's bits 3/5 (the
                        // add16x/add16y ruling, as DAD's).
                        let hi = (sum >> 8) as u8;
                        self.x = hi & 0x08 != 0;
                        self.y = hi & 0x20 != 0;
                        if iy {
                            self.iy = sum;
                        } else {
                            self.ix = sum;
                        }
                        Some(15)
                    }
                    0x21 | 0x2A => {
                        // LD ix,nn / LD ix,(nn): little-endian.
                        self.pc = self.pc.wrapping_add(1);
                        if sub == 0x21 {
                            let v = self.imm16(bus);
                            if iy {
                                self.iy = v;
                            } else {
                                self.ix = v;
                            }
                        } else {
                            let addr = self.imm16(bus);
                            let lo = bus.read(addr);
                            let hi = bus.read(addr.wrapping_add(1));
                            if iy {
                                self.iy = ((hi as u16) << 8) | lo as u16;
                            } else {
                                self.ix = ((hi as u16) << 8) | lo as u16;
                            }
                        }
                        Some(if sub == 0x21 { 14 } else { 20 })
                    }
                    0x22 => {
                        // LD (nn),ix: little-endian store.
                        self.pc = self.pc.wrapping_add(1);
                        let addr = self.imm16(bus);
                        bus.write(addr, (base & 0xFF) as u8);
                        bus.write(addr.wrapping_add(1), (base >> 8) as u8);
                        Some(20)
                    }
                    0x23 | 0x2B => {
                        // INC ix / DEC ix: no flag effect.
                        self.pc = self.pc.wrapping_add(1);
                        let v = if sub == 0x23 {
                            base.wrapping_add(1)
                        } else {
                            base.wrapping_sub(1)
                        };
                        if iy {
                            self.iy = v;
                        } else {
                            self.ix = v;
                        }
                        Some(10)
                    }
                    0x24 | 0x25 | 0x2C | 0x2D => {
                        // INC/DEC ixh/ixl: the documented S/Z/H(bit-3)/
                        // P-V(overflow) flags, C untouched, N the
                        // hardwired bit until M7.
                        self.pc = self.pc.wrapping_add(1);
                        let half = (base >> 8) as u8;
                        let low = base as u8;
                        let (new_half, new_low) = if sub == 0x24 || sub == 0x25 {
                            let r = if sub == 0x24 {
                                half.wrapping_add(1)
                            } else {
                                half.wrapping_sub(1)
                            };
                            self.flags_incdec(half, r, sub == 0x24);
                            (r, low)
                        } else {
                            let r = if sub == 0x2C {
                                low.wrapping_add(1)
                            } else {
                                low.wrapping_sub(1)
                            };
                            self.flags_incdec(low, r, sub == 0x2C);
                            (half, r)
                        };
                        let new_base = (u16::from(new_half) << 8) | u16::from(new_low);
                        if iy {
                            self.iy = new_base;
                        } else {
                            self.ix = new_base;
                        }
                        Some(8)
                    }
                    0x26 | 0x2E => {
                        // LD IXH/IXL,n (the mod=00, rm=4/5 slot): the
                        // immediate follows — there is NO displacement
                        // byte (ZEXDOC's ld <ixh,ixl,iyh,iyl>,nn group).
                        self.pc = self.pc.wrapping_add(1);
                        let n = bus.read(self.pc);
                        self.pc = self.pc.wrapping_add(1);
                        let new_base = if sub == 0x26 {
                            (u16::from(n) << 8) | (base & 0xFF)
                        } else {
                            (base & 0xFF00) | u16::from(n)
                        };
                        if iy {
                            self.iy = new_base;
                        } else {
                            self.ix = new_base;
                        }
                        Some(11)
                    }
                    0x34 | 0x35 => {
                        // INC/DEC (ix+d): the documented flags.
                        self.pc = self.pc.wrapping_add(1);
                        let d = self.disp(bus);
                        let addr = base.wrapping_add(d as i16 as u16);
                        let v = bus.read(addr);
                        let r = if sub == 0x34 {
                            v.wrapping_add(1)
                        } else {
                            v.wrapping_sub(1)
                        };
                        bus.write(addr, r);
                        self.flags_incdec(v, r, sub == 0x34);
                        Some(23)
                    }
                    0x36 => {
                        // LD (ix+d),n.
                        self.pc = self.pc.wrapping_add(1);
                        let d = self.disp(bus);
                        let addr = base.wrapping_add(d as i16 as u16);
                        let n = bus.read(self.pc);
                        self.pc = self.pc.wrapping_add(1);
                        bus.write(addr, n);
                        Some(19)
                    }
                    0x76 => {
                        // DD/FD 76: a TWO-BYTE NO-OP on real hardware —
                        // pc advances by two, no register/memory side
                        // effect (NOT the 8080 HALT: sst `dd 76`/`fd 76`
                        // 0/1000 on the fallthrough, which left pc on the
                        // sub-op byte and stopped the CPU; the goldens'
                        // case 0000 pins pc+2, everything else untouched).
                        self.pc = self.pc.wrapping_add(1);
                        Some(8)
                    }
                    0x40..=0x7F if sub != 0x76 => {
                        // mod=01 LD group. rm in bits 2-0 selects the
                        // source of the 0x70-0x77 stores (src 4/5 =
                        // H/L, pinned by st8ix2's CRC). reg == 6 with
                        // rm != 6: LD (ix+d),r. rm == 6 otherwise: LD
                        // r,(ix+d) with dest 4/5 = H/L (pinned by ld8ix2's
                        // CRC). Everything else (reg != 6, rm != 6): LD
                        // r,r' with 4/5 = IXH/IXL on both sides (the
                        // ld8rrx CRC 478ba36b pins it; the fixture's
                        // hardware keeps the index halves only for the
                        // reg-to-reg move). A displacement byte follows
                        // ONLY when one of the two operands is (ix+d)
                        // (reg == 6 or rm == 6): the register-direct
                        // cells (e.g. FD 6F = LD L,A, DD 44 = LD B,IXH)
                        // are two bytes and must not swallow the next
                        // instruction's first byte — HI-TECH CPP's
                        // sign-extend idiom `FD 6F 17 9F 67` desynced
                        // the stream on the phantom byte (M5a-4).
                        self.pc = self.pc.wrapping_add(1);
                        let has_disp = sub & 0x38 == 0x30 || sub & 7 == 6;
                        let d = if has_disp { self.disp(bus) } else { 0 };
                        let addr = base.wrapping_add(d as i16 as u16);
                        if sub & 0x38 == 0x30 {
                            // LD (ix+d),r
                            let v = self.get_r(bus, sub & 7);
                            bus.write(addr, v);
                            Some(19)
                        } else if sub & 7 == 6 {
                            // LD r,(ix+d)
                            let v = bus.read(addr);
                            self.set_r(bus, (sub >> 3) & 7, v);
                            Some(19)
                        } else {
                            // LD r,r' (index halves for 4/5)
                            let v = match sub & 7 {
                                4 => (base >> 8) as u8,
                                5 => base as u8,
                                _ => self.get_r(bus, sub & 7),
                            };
                            match (sub >> 3) & 7 {
                                4 => {
                                    if iy {
                                        self.iy = (self.iy & 0xFF) | (u16::from(v) << 8);
                                    } else {
                                        self.ix = (self.ix & 0xFF) | (u16::from(v) << 8);
                                    }
                                }
                                5 => {
                                    if iy {
                                        self.iy = (self.iy & 0xFF00) | u16::from(v);
                                    } else {
                                        self.ix = (self.ix & 0xFF00) | u16::from(v);
                                    }
                                }
                                r => self.set_r(bus, r, v),
                            }
                            Some(8)
                        }
                    }
                    0x80..=0xBF if sub & 7 == 6 || sub & 7 == 4 || sub & 7 == 5 => {
                        // mod=10. rm=6: the eight ALU ops on (ix+d)
                        // (displacement follows). rm=4/5: the eight ALU
                        // ops on IXH/IXL with NO displacement —
                        // ZEXDOC's alu8rx `<0ddh,084h>` (ADD A,IXH) and
                        // the inc vector cycling rm 4<->5 and DD<->FD.
                        self.pc = self.pc.wrapping_add(1);
                        let (v, cyc) = if sub & 7 == 6 {
                            let d = self.disp(bus);
                            (bus.read(base.wrapping_add(d as i16 as u16)), 19)
                        } else {
                            (
                                if sub & 7 == 4 {
                                    (base >> 8) as u8
                                } else {
                                    base as u8
                                },
                                8,
                            )
                        };
                        match (sub >> 3) & 7 {
                            0 => self.add(v, false),
                            1 => self.add(v, self.cy),
                            2 => self.sub(v, false),
                            3 => self.sub(v, self.cy),
                            4 => {
                                let a = self.a;
                                self.logic(a & v, v, true)
                            }
                            5 => {
                                let a = self.a;
                                self.logic(a ^ v, v, false)
                            }
                            6 => {
                                let a = self.a;
                                self.logic(a | v, v, false)
                            }
                            _ => self.cmp(v),
                        }
                        Some(cyc)
                    }
                    0xCB => {
                        // DD CB d op: the displacement is consumed and the
                        // operand is ALWAYS the memory at (ix+d), whatever
                        // the op byte's rm field (SingleStepTests `dd cb`:
                        // mem RMW in 1000/1000 cases of every op file),
                        // AND for rm!=6 the result ALSO lands in the
                        // register the op names (the goldens' `b` field:
                        // b = op(mem) in 1000/1000 of c0/80/00, untouched
                        // in the rm=6 files; the tape's 079/084 CRCs —
                        // registers+flags only — need it). BIT never
                        // writes. BIT's X/Y come from the effective
                        // address's high byte for EVERY rm (sst `dd cb
                        // __ 40`: addrhi 1000/1000, the operand 236).
                        self.pc = self.pc.wrapping_add(1);
                        let d = self.disp(bus);
                        let sub2 = bus.read(self.pc);
                        self.fetch_r(); // the op byte's own M1 fetch (DD CB = 3)
                        self.pc = self.pc.wrapping_add(1);
                        let addr = base.wrapping_add(d as i16 as u16);
                        let v = bus.read(addr);
                        let (res, mem_cyc) = self.cb_calc(sub2, v, Some((addr >> 8) as u8));
                        if let Some(res) = res {
                            bus.write(addr, res);
                            if (sub2 & 7) != 6 {
                                self.set_r(bus, sub2 & 7, res);
                            }
                        }
                        Some(mem_cyc + 8)
                    }
                    0xE1 | 0xE3 | 0xE5 => {
                        // POP ix / EX (SP),ix / PUSH ix: the high byte
                        // lands first (the 8080 PUSH order). E5 was an M6
                        // gap — it fell through to the 8080's PUSH HL;
                        // z80_undoc's DD/FD probes caught it. E3 was in
                        // the same fall-through (PUSH ix) until
                        // SingleStepTests' `fd e3` caught it — and the
                        // HI-TECH C driver's call trampoline (6000h:
                        // `FD E3` ... `FD E9`) needs the real swap to
                        // pull its return address into IY.
                        self.pc = self.pc.wrapping_add(1);
                        if sub == 0xE1 {
                            let lo = self.pop(bus);
                            let hi = self.pop(bus);
                            if iy {
                                self.iy = ((hi as u16) << 8) | lo as u16;
                            } else {
                                self.ix = ((hi as u16) << 8) | lo as u16;
                            }
                            Some(14)
                        } else if sub == 0xE3 {
                            // EX (SP),ix: the index swaps with the word
                            // at (SP); SP does not move, flags untouched
                            // (XTHL's shape with the index for HL).
                            let lo = bus.read(self.sp);
                            let hi = bus.read(self.sp.wrapping_add(1));
                            bus.write(self.sp, base as u8);
                            bus.write(self.sp.wrapping_add(1), (base >> 8) as u8);
                            if iy {
                                self.iy = ((hi as u16) << 8) | lo as u16;
                            } else {
                                self.ix = ((hi as u16) << 8) | lo as u16;
                            }
                            Some(23)
                        } else {
                            self.push(bus, (base >> 8) as u8);
                            self.push(bus, base as u8);
                            Some(15)
                        }
                    }
                    0xE9 => {
                        // JP (ix): pc <- the index.
                        self.pc = self.pc.wrapping_add(1);
                        if iy {
                            self.pc = self.iy;
                        } else {
                            self.pc = self.ix;
                        }
                        Some(8)
                    }
                    0xF9 => {
                        // LD SP,ix.
                        self.pc = self.pc.wrapping_add(1);
                        self.sp = base;
                        Some(10)
                    }
                    0x37 => {
                        // SCF under the prefix: the sst generator's SCF
                        // skips its X/Y clear for DD/FD, so X/Y = the OLD
                        // bits OR'd with A's 3/5 (verified 1000/1000 over
                        // the fd 37 corpus: X=oldX|A3, Y=oldY|A5, C=1,
                        // N=H=0, S/Z/PV untouched, A/AF' never swap —
                        // TDD tests/sst_fd_37.rs). The plain (unprefixed)
                        // 0x37 arm above keeps its own rule.
                        self.pc = self.pc.wrapping_add(1);
                        self.cy = true;
                        self.ac = false;
                        self.n = false;
                        self.x = self.x || self.a & 0x08 != 0;
                        self.y = self.y || self.a & 0x20 != 0;
                        Some(4)
                    }
                    0x3F => {
                        // CCF under the prefix: same generator rule as the
                        // 0x37 arm — CCF's X/Y handling is skipped for
                        // DD/FD, so X = oldX|A3, Y = oldY|A5 (verified
                        // 1000/1000 over the dd 3f corpus), C = ~C,
                        // H = old C, N = 0, S/Z/PV untouched, A/AF'
                        // never swap. The plain (unprefixed) 0x3F arm
                        // keeps its own rule.
                        self.pc = self.pc.wrapping_add(1);
                        let old = self.cy;
                        self.cy = !old;
                        self.ac = old;
                        self.n = false;
                        self.x = self.x || self.a & 0x08 != 0;
                        self.y = self.y || self.a & 0x20 != 0;
                        Some(4)
                    }
                    _ => {
                        // Unknown sub-op: real hardware IGNORES the prefix
                        // and runs SUB as a plain Z80 opcode (sst goldens:
                        // DD C9 = RET, DD D9 = EXX, DD 01 = LD BC,nn,
                        // DD 80 = ADD A,B with Z80 flags, DD FB = EI,
                        // DD C7 = RST 0, DD 3D = DEC A). Consume the sub
                        // byte and re-enter the decode with it — the old
                        // fallthrough returned None with pc on the sub,
                        // so the 8080 decode ran the PREFIX byte as a
                        // one-byte no-op and left SUB for the NEXT step:
                        // one hardware instruction split in two, and the
                        // stream desyncs (a Castaway loader-death suspect;
                        // the death itself is unfixed, wiki/Castaway Loader
                        // Death). DD 27 is DAA under the prefix and passes
                        // (sst 1000/1000). pc stays ON the sub-op:
                        // execute() fetches it as the opcode and advances
                        // past it, so the pair is one pc+2 instruction.
                        Some(self.execute(bus))
                    }
                }
            }
            _ => None,
        }
    }

    fn execute<B: Bus>(&mut self, bus: &mut B) -> u8 {
        let op = bus.read(self.pc);
        self.pc = self.pc.wrapping_add(1);
        // Z80 layer (M3–M5): opcodes that mean something else on the Z80
        // (`EX AF,AF'`, `EXX`, `DJNZ`, the JR family, the ED and CB prefix
        // groups) intercept before the 8080 decode; pc
        // already points past the opcode, as in the 8080 match below.
        // Everything else — including unknown CB sub-opcodes — falls
        // through to the 8080 instruction set unchanged; unknown ED
        // sub-opcodes are no-ops inside the Z80 layer (they must not run
        // as their 8080 meanings — z80doc's 012 NEG' sweep).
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
                // STAX rp (BC/DE): (rp) <- A. The core's Z80 path falls
                // through unknown opcodes to the 8080 decode, and the
                // guest's own code relies on it: BBC BASIC's line editor
                // stores the typed characters with 0x12 (LD (DE),A) at
                // 0x0EFD (basic_m2) — a Z80-only no-op here broke it.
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
                if self.kind == CpuKind::Z80 {
                    // M7: the documented Z80 flags (overflow P/V, N=0).
                    self.flags_incdec(v, result, true);
                } else {
                    self.ac = (v & 0xF) + 1 > 0xF;
                    self.flags_szp(result);
                }
                self.set_r(bus, r, result);
                5
            }
            0x34 => {
                // INR M
                let v = bus.read(self.hl());
                let result = v.wrapping_add(1);
                if self.kind == CpuKind::Z80 {
                    self.flags_incdec(v, result, true);
                } else {
                    self.ac = (v & 0xF) + 1 > 0xF;
                    self.flags_szp(result);
                }
                bus.write(self.hl(), result);
                10
            }
            0x05 | 0x0D | 0x15 | 0x1D | 0x25 | 0x2D | 0x3D => {
                let r = (op >> 3) & 7; // DCR r (carry untouched)
                let v = self.get_r(bus, r);
                let result = v.wrapping_sub(1);
                if self.kind == CpuKind::Z80 {
                    // M7: the documented Z80 flags (overflow P/V, N=1,
                    // H = the borrow — not the 8080's no-borrow AC).
                    self.flags_incdec(v, result, false);
                } else {
                    // Hardware model: AC = no borrow out of bit 3.
                    self.ac = v & 0xF != 0;
                    self.flags_szp(result);
                }
                self.set_r(bus, r, result);
                5
            }
            0x35 => {
                // DCR M
                let v = bus.read(self.hl());
                let result = v.wrapping_sub(1);
                if self.kind == CpuKind::Z80 {
                    self.flags_incdec(v, result, false);
                } else {
                    self.ac = v & 0xF != 0;
                    self.flags_szp(result);
                }
                bus.write(self.hl(), result);
                10
            }
            // ---- 16-bit add ----
            0x09 | 0x19 | 0x29 | 0x39 => {
                let rp = (op >> 4) & 3; // DAD rp: HL += rp
                let src = self.get_rp(rp);
                let orig = self.hl();
                let sum = u32::from(orig) + u32::from(src);
                self.h = (sum >> 8) as u8;
                self.l = sum as u8;
                self.cy = sum > 0xFFFF;
                if self.kind == CpuKind::Z80 {
                    // ADD HL,rr: H = the carry out of bit 11, N = 0
                    // (S/Z/P untouched) — ZEXDOC's add hl group. X/Y =
                    // the result high byte's bits 3/5 (z80_m10's add16
                    // ruling: the resHi-only flip delta equals the
                    // FF-masked target exactly).
                    self.ac = (orig & 0xFFF) + (src & 0xFFF) > 0xFFF;
                    self.n = false;
                    let hi = (sum >> 8) as u8;
                    self.x = hi & 0x08 != 0;
                    self.y = hi & 0x20 != 0;
                }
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
                if self.kind == CpuKind::Z80 {
                    // M7: N=0, H=0, X/Y from the result; S/Z/P untouched.
                    self.n = false;
                    self.ac = false;
                    self.x = self.a & 0x08 != 0;
                    self.y = self.a & 0x20 != 0;
                }
                4
            }
            0x0F => {
                // RRC
                let bit = self.a & 1;
                self.a = (self.a >> 1) | (bit << 7);
                self.cy = bit != 0;
                if self.kind == CpuKind::Z80 {
                    self.n = false;
                    self.ac = false;
                    self.x = self.a & 0x08 != 0;
                    self.y = self.a & 0x20 != 0;
                }
                4
            }
            0x17 => {
                // RAL (rotate left through carry)
                let bit = self.a >> 7;
                let cin = self.cy as u8;
                self.a = (self.a << 1) | cin;
                self.cy = bit != 0;
                if self.kind == CpuKind::Z80 {
                    self.n = false;
                    self.ac = false;
                    self.x = self.a & 0x08 != 0;
                    self.y = self.a & 0x20 != 0;
                }
                4
            }
            0x1F => {
                // RAR (rotate right through carry)
                let bit = self.a & 1;
                let cin = self.cy as u8;
                self.a = (self.a >> 1) | (cin << 7);
                self.cy = bit != 0;
                if self.kind == CpuKind::Z80 {
                    self.n = false;
                    self.ac = false;
                    self.x = self.a & 0x08 != 0;
                    self.y = self.a & 0x20 != 0;
                }
                4
            }
            0x27 => self.daa(),
            0x2F => {
                self.a = !self.a; // CMA (no flags on the 8080)
                if self.kind == CpuKind::Z80 {
                    // M7: the CPCWiki column — H=1, N=1, X/Y from ~A.
                    self.ac = true;
                    self.n = true;
                    self.x = self.a & 0x08 != 0;
                    self.y = self.a & 0x20 != 0;
                }
                4
            }
            0x37 => {
                self.cy = true; // STC
                if self.kind == CpuKind::Z80 {
                    // H=0, N=0 (the CPCWiki column). X/Y follow the sst
                    // generator's SCF: the `X = Y = 0` clear runs only when
                    // Q != 0 (then X/Y = A's bits 3/5, the old daa-group
                    // ruling); with Q == 0 the clear is skipped and X/Y =
                    // the OLD bits OR'd with A's 3/5 (verified 1000/1000
                    // over the 37 corpus; TDD tests/sst_37.rs).
                    self.ac = false;
                    self.n = false;
                    if self.q != 0 {
                        self.x = self.a & 0x08 != 0;
                        self.y = self.a & 0x20 != 0;
                    } else {
                        self.x = self.x || self.a & 0x08 != 0;
                        self.y = self.y || self.a & 0x20 != 0;
                    }
                }
                4
            }
            0x3F => {
                if self.kind == CpuKind::Z80 {
                    // M7: H := old C, C := ~C, N=0 (the CPCWiki row). X/Y
                    // follow the sst generator's CCF: the `X = Y = 0`
                    // clear runs only when Q != 0 (then X/Y = A's bits
                    // 3/5); with Q == 0 the clear is skipped and X/Y = the
                    // OLD bits OR'd with A's 3/5 (verified 1000/1000 over
                    // the 3f corpus; same Q rule as the 0x37 arm; TDD
                    // tests/sst_3f.rs).
                    let old = self.cy;
                    self.ac = old;
                    self.cy = !old;
                    self.n = false;
                    if self.q != 0 {
                        self.x = self.a & 0x08 != 0;
                        self.y = self.a & 0x20 != 0;
                    } else {
                        self.x = self.x || self.a & 0x08 != 0;
                        self.y = self.y || self.a & 0x20 != 0;
                    }
                } else {
                    self.cy = !self.cy; // CMC
                }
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
                // IN p (8080): A <- port p. IN A,(n) (Z80): the port's high
                // byte comes from A — "XOR A/IN A,(FE)" reads the AND of all
                // eight keyboard half-rows (48K reference, Port 0xfe). The
                // Space Invaders bus answers ports 1/2/3; the CP/M bus has
                // no ports (open-bus 0xFF).
                let port = bus.read(self.pc);
                self.pc = self.pc.wrapping_add(1);
                if self.kind == CpuKind::Z80 {
                    let p16 = ((self.a as u16) << 8) | u16::from(port);
                    self.a = bus.in_port16(p16);
                } else {
                    self.a = bus.in_port16(u16::from(port));
                }
                10
            }
            0xD3 => {
                // OUT p (8080): port <- A. OUT (n),A (Z80): the port's high
                // byte comes from A (the Spectrum border lands there: any
                // even port addresses the ULA, bits 0-2 = border colour).
                let port = bus.read(self.pc);
                self.pc = self.pc.wrapping_add(1);
                if self.kind == CpuKind::Z80 {
                    let p16 = ((self.a as u16) << 8) | u16::from(port);
                    bus.out_port16(p16, self.a);
                } else {
                    bus.out_port16(u16::from(port), self.a);
                }
                10
            }
            // ---- machine control (Intel 8080 manual) ----
            0xF3 => {
                // DI: interrupts off at once (CPCWiki: "iff1 := 0, iff2 := 0").
                self.int_on = false;
                self.iff2 = false;
                4
            }
            0xFB => {
                // EI: IFF1 = IFF2 = 1 at once (sst fb/dd fb/fd fb goldens —
                // tests/sst_fb_ei.rs pins the corpus cases).
                self.int_on = true;
                self.iff2 = true;
                4
            }
            // Undefined on the 8080 / 8085-only (RIM SIM): no-op.
            _ => 4,
        }
    }

    /// DAA: adjust A to packed BCD. The Z80 (M7) follows the CPCWiki
    /// Effect column: with N, subtract 6 when H or (A & 0F) > 9 and 0x60
    /// when C or A > 0x99; without N, add instead; then C := C OR (A >
    /// 0x99), H := A.4 XOR tmp.4, S/Z/P-V/X/Y from tmp, N untouched. The
    /// 8080 keeps its own algorithm (Intel manual 3-19, verified against
    /// the 8080EXM `<daa,cma,stc,cmc>` group oracle in tests/m6_daa.rs):
    /// (1) lower nibble > 9 or AC set -> add 6; (2) upper nibble now > 9,
    /// or CY set, or that first addition carried out of bit 7 -> add 0x60
    /// and set CY; AC is rewritten as the carry out of bit 3 of the first
    /// correction step (no bit-3 carry -> AC cleared, which is what
    /// CPUTEST 0067H expects). The upper test takes the first addition's
    /// carry-out of bit 7, not its half-carry: with only a half-carry
    /// (e.g. A=0Fh, AC=CY=0 -> 15h) no upper correction runs.
    fn daa(&mut self) -> u8 {
        if self.kind == CpuKind::Z80 {
            let a = self.a;
            let (h, c, n) = (self.ac, self.cy, self.n);
            let mut tmp = a;
            if n {
                if h || (a & 0x0F) > 9 {
                    tmp = tmp.wrapping_sub(6);
                }
                if c || a > 0x99 {
                    tmp = tmp.wrapping_sub(0x60);
                }
            } else {
                if h || (a & 0x0F) > 9 {
                    tmp = tmp.wrapping_add(6);
                }
                if c || a > 0x99 {
                    tmp = tmp.wrapping_add(0x60);
                }
            }
            self.a = tmp;
            self.cy = c || a > 0x99;
            self.ac = (a ^ tmp) & 0x10 != 0; // A.4 XOR tmp.4
            self.flags_szp(tmp); // S/Z/P-V (parity)/X/Y from tmp; N stays
            4
        } else {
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
}

/// CP/M BDOS bus: the 64K memory a .COM program runs in (loaded at 0100h),
/// `CALL 5` with fn 0/1/2/6/9/11/12/32 served (see [`run_cpm`]) — fn 2/6/9
/// printing into `out` (NUL is never recorded — the console is terminal-like),
/// fn 0 or a jump to 0000h halting.
pub struct CpmBus {
    mem: Vec<u8>,
    /// Everything BDOS printed, in order.
    pub out: Vec<u8>,
    /// Set when the program finishes (fn 0 or PC == 0).
    pub halted: bool,
    /// Optional console sink: every byte BDOS records is also written here
    /// as it is produced, so a runner can stream output instead of dumping
    /// it at the end (the quick-runner fix item). `out` stays complete for
    /// callers that read it afterwards.
    sink: Option<Box<dyn Write>>,
}

impl Default for CpmBus {
    fn default() -> CpmBus {
        CpmBus {
            mem: vec![0; 0x10000],
            out: Vec::new(),
            halted: false,
            sink: None,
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

    /// Stream console output: every byte BDOS records is also written to
    /// `sink` as it is produced, flushed on CR/LF like a terminal's line
    /// buffering. Write errors are ignored — the run is the product, the
    /// sink is a display; `out` keeps the full transcript either way.
    pub fn set_sink(&mut self, sink: Box<dyn Write>) {
        self.sink = Some(sink);
    }
}

/// Record one console byte: into `out` and, when a sink is set, to the sink
/// as it is produced (CR/LF flush, so a line reaches the screen as soon as
/// it ends).
fn emit(bus: &mut CpmBus, ch: u8) {
    bus.out.push(ch);
    if let Some(sink) = bus.sink.as_mut() {
        let _ = sink.write_all(&[ch]);
        if ch == b'\r' || ch == b'\n' {
            let _ = sink.flush();
        }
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
/// halts, fn 1/11 answer "no console input" (the runner has none: A=0),
/// fn 2 prints the character in E, fn 6 is direct console I/O (E=0FFh
/// polls input — 0, nothing waiting; any other E prints that character,
/// the CP/M 2.2 convention), fn 9 prints the `$`-terminated string at DE
/// (a NUL prints nothing, like on a terminal), fn 12 returns the version
/// word (HL=0022h, A=0x22 — CP/M 2.2 as the real BDOS returns it), fn 32
/// returns the user number (A=0) — then return to the address the CALL
/// pushed. Returns the total cycles executed.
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
                1 => {
                    // CPMRCON — read console. The `cpm` runner has no
                    // console input at all (it is a batch runner, GOAL),
                    // so the honest answer is "no character": A=0, the
                    // EOF-like value a waiting reader can act on. (The
                    // real BDOS blocks here; blocking with no console
                    // would hang every reader.)
                    cpu.a = 0;
                }
                2 => {
                    if cpu.e != 0 {
                        emit(bus, cpu.e);
                    }
                }
                6 => {
                    // CPMDCIO — direct console I/O (cpm-bdos.html fn 6):
                    // E=0FFh returns a character without echoing if one
                    // is waiting, zero if none is available; any other E
                    // value outputs the character in E ("values of E not
                    // supported on a particular system will output the
                    // character" — the CP/M 2.2 convention the HI-TECH C
                    // library's CPMDCIO writer relies on). With no console
                    // input the poll answer is 0.
                    if cpu.e == 0xFF {
                        cpu.a = 0;
                    } else if cpu.e != 0 {
                        emit(bus, cpu.e);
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
                            emit(bus, ch);
                        }
                        addr = addr.wrapping_add(1);
                    }
                }
                11 => {
                    // CPMICON — interrogate console ready: zero, no
                    // character is waiting (no console input, as fn 1).
                    cpu.a = 0;
                }
                12 => {
                    // CPMVERS — return version number: CP/M 2.2, version
                    // 22h, as the real BDOS returns it (OS3BDOS's func12:
                    // `mvi a,dvers / sta aret`, and goback's `lhld aret`
                    // hands the word back in HL and A). The HI-TECH C
                    // startup reads H/L here to tell MP/M (H=1) and
                    // CP/M 3+ (L>=30h) from CP/M 2.2 — stale H/L sent it
                    // down the wrong branch (T5).
                    cpu.h = 0;
                    cpu.l = 0x22;
                    cpu.a = 0x22;
                }
                32 => {
                    // F_USERNUM — get/set user number (cpm-bdos.html fn
                    // 32): E=0FFh returns the current number in A. The
                    // runner has no user concept and CP/M 2.2 boots at
                    // user 0, so the answer is always 0. The HI-TECH C
                    // exit path queries it; without an answer the run
                    // never ends (T5).
                    cpu.a = 0;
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

/// ZX Spectrum 48K frame: (64+192+56) lines x 224 T-states = 69888 T
/// (48K reference "48K ZX Spectrum"; GOAL "Facts about the target") — one
/// maskable interrupt per frame, 50.08 Hz, IM1 (vector 0038h).
pub const SP_FRAME_TSTATES: u64 = 69_888;

/// ZX Spectrum 48K hardware (GOAL "Facts about the target", 48K reference):
///
/// - 16K ROM at 0000-3FFF: readable, writes ignored;
/// - 48K RAM at 4000-FFFF; the ULA draws the screen from the lowest 6912
///   bytes at 0x4000 (the renderer applies GOAL's interleaved layout) and
///   the attributes at 0x5800;
/// - OUT to any even port: bits 0-2 = border colour (bits 3/4 MIC/EAR are
///   sound — a GOAL non-goal — and ignored);
/// - IN from an even port: the keyboard half-row selected by the zero bits
///   of A8-A15 (the Z80's IN A,(n) takes the high byte from A; IN r,(C)
///   from B): bits 0-4 = that row's five keys, 0 = pressed; several rows
///   selected reads the logical AND of them (48K reference, Port 0xfe);
///   bit 6 = the EAR tape input (quiet reads 0 — the z80doc fixture's
///   author read 0xBF at the suite's `.incheck` gate; the 48K reference's
///   bit-6 value is machine/OUT-dependent, GOAL excludes the speaker
///   circuitry), bits 5 and 7 read 1;
/// - odd ports: the open bus (0xFF);
/// - one IM1 maskable interrupt per 69888-T-state frame.
pub struct SpectrumBus {
    rom: [u8; 0x4000],
    ram: [u8; 0xC000],
    border: u8,
    /// Pressed keys per half-row, bit 0 first (row 0 = A8: SHIFT Z X C V;
    /// row 7 = A15: SPACE SYM-SHIFT M N B — GOAL's keyboard map).
    keys: [u8; 8],
    /// A key has been pressed since power-on — the Spectrum's first-key
    /// state (the ROM's key path runs the editor's entry transition on the
    /// first key, exactly once).
    saw_key: bool,
    ear: bool,
    /// CPU cycles seen so far, fed by the runner via `note_cycles`.
    seen: u64,
    irq_pending: Option<u8>,
    /// Screen hold (M3a-2c-r2e): the runner's post-RUN state where the
    /// bus reloads the ROM's frame-sync counter SCR-CT (0x5C8C) at frame
    /// boundaries — see `set_scr_hold`.
    scr_hold: bool,
}

impl SpectrumBus {
    /// A machine with `rom` loaded at 0000h (zero-padded up to 16K), RAM
    /// zeroed, border black, no keys, EAR quiet (bit 6 reads 0 — the
    /// z80doc fixture's author read 0xBF at the suite's `.incheck` gate on
    /// his real 48K; main.asm `cp 0xbf` / "Expected:BF", changes.txt 1.1.
    /// The 48K reference's bit-6 value is machine/OUT-dependent — GOAL
    /// excludes the MIC/EAR speaker circuitry — so the quiet state pins the
    /// fixture's observed value).
    pub fn new(rom: &[u8]) -> SpectrumBus {
        assert!(rom.len() <= 0x4000, "ROM image overflows 0000-3FFF");
        let mut bus = SpectrumBus {
            rom: [0; 0x4000],
            ram: [0; 0xC000],
            border: 0,
            keys: [0; 8],
            saw_key: false,
            ear: false,
            seen: 0,
            irq_pending: None,
            scr_hold: false,
        };
        bus.rom[..rom.len()].copy_from_slice(rom);
        bus
    }

    /// Press or release one key: `row` 0-7 = half-rows A8-A15, `bit` 0-4 =
    /// the key's position in the row (GOAL's map). A pressed key stays
    /// pressed until released (the terminal's auto-repeat holds it down).
    pub fn set_key(&mut self, row: u8, bit: u8, pressed: bool) {
        let (row, bit) = (usize::from(row & 7), usize::from(bit & 7));
        if pressed {
            self.keys[row] |= 1 << bit;
            self.saw_key = true;
        } else {
            self.keys[row] &= !(1 << bit);
        }
    }

    /// A key has been pressed since power-on (the ROM's key path runs the
    /// editor's entry transition on the first key, exactly once).
    pub fn saw_key(&self) -> bool {
        self.saw_key
    }

    /// The EAR tape input (bit 6 of IN 0xFE): M3a feeds it from the tape.
    pub fn set_ear(&mut self, on: bool) {
        self.ear = on;
    }

    /// Screen hold (M3a-2c-r2e): once set (the runner's autostart RUN
    /// frame), every frame boundary `note_cycles` crosses reloads the ROM's
    /// frame-sync counter SCR-CT (0x5C8C) from 1 to 22 — the ROM's own
    /// bottom-hit reload value `SCR-CT = 24 - B` at the observed B == 2
    /// (0C8D-0C90). Without it the counter DEC's to 0, the ROM takes its
    /// `scroll?` prompt (0C88) and the machine falls into the 0x15DE wait
    /// loop — the z80doc freeze. Off (default): the bus never writes it.
    pub fn set_scr_hold(&mut self, on: bool) {
        self.scr_hold = on;
    }

    /// Take the pending frame interrupt (the ULA's INTA byte for IM1 —
    /// the core's `service_irq` jumps to 0038h), if any.
    pub fn take_irq(&mut self) -> Option<u8> {
        self.irq_pending.take()
    }

    /// Feed the CPU's total cycle count; queues the interrupt for the frame
    /// boundaries crossed since the previous call (one per 69888 T-states).
    /// The most recent event wins.
    pub fn note_cycles(&mut self, total: u64) {
        if total <= self.seen {
            return;
        }
        let frame = SP_FRAME_TSTATES;
        let mut f = self.seen / frame;
        while (f + 1) * frame <= total {
            self.irq_pending = Some(0x38);
            // M3a-2c-r2e: in screen hold, reload the ROM's frame-sync
            // counter SCR-CT (0x5C8C) before its DEC reaches the `scroll?`
            // trigger — 22 = the ROM's own 24 - B reload at B == 2.
            if self.scr_hold && self.ram[(0x5C8C - 0x4000) as usize] == 1 {
                self.ram[(0x5C8C - 0x4000) as usize] = 22;
            }
            f += 1;
        }
        self.seen = total;
    }

    /// Border colour (bits 0-2 of the last even-port OUT).
    /// The snapshot's border byte (Spectrum M5a): the OUT to the ULA's port
    /// semantics — bits 0-2 (the border colour), the rest ignored.
    pub fn set_border(&mut self, v: u8) {
        self.border = v & 7;
    }

    pub fn border(&self) -> u8 {
        self.border & 7
    }

    /// Memory byte for the renderer without borrowing mutably (0 outside
    /// the mapped ROM/RAM).
    pub fn peek(&self, addr: u16) -> u8 {
        match addr {
            0x0000..=0x3FFF => self.rom[addr as usize],
            0x4000..=0xFFFF => self.ram[(addr - 0x4000) as usize],
        }
    }
}

impl Bus for SpectrumBus {
    fn read(&mut self, addr: u16) -> u8 {
        match addr {
            0x0000..=0x3FFF => self.rom[addr as usize],
            _ => self.ram[(addr - 0x4000) as usize], // 0x4000-0xFFFF
        }
    }

    fn write(&mut self, addr: u16, v: u8) {
        if addr >= 0x4000 {
            self.ram[(addr - 0x4000) as usize] = v;
        } // ROM: ignored
    }

    fn in_port16(&mut self, port: u16) -> u8 {
        if port & 1 != 0 {
            return 0xFF; // odd port: no device, open bus
        }
        let hi = (port >> 8) as u8;
        let mut pressed_any = 0u8;
        for (r, &pressed) in self.keys.iter().enumerate() {
            if hi & (1u8 << r) == 0 {
                pressed_any |= pressed;
            }
        }
        // bits 0-4: 0 where any selected row has the key pressed (the AND
        // of the rows); bit 5 and 7 always 1; bit 6 = EAR (quiet reads 0 —
        // the z80doc author's 48K read 0xBF at the `.incheck` gate);
        // bits 8+ unused.
        (0x1F & !pressed_any) | 0x80 | 0x20 | (u8::from(self.ear) << 6)
    }

    fn out_port16(&mut self, port: u16, v: u8) {
        if port & 1 == 0 {
            self.border = v & 7; // any even port addresses the ULA
        }
        // bits 3/4 (MIC/EAR speaker): sound is a GOAL non-goal — ignored.
    }
}
