//! M4c — DD/FD 0x62-0x7F per the sst corpus (real hardware), not the 8080
//! fallthrough. The 21:06 handoff's death trace: the game hits `fd 62` and
//! the fallthrough jumped away; the register-direct cells (M5a-4) now route
//! the 0x62-0x7F register-form sub-ops, and sst pins the rest: `dd 76` /
//! `fd 76` are TWO-BYTE NO-OPS — pc+2, every register, sp and memory
//! untouched (NOT the 8080 HALT, which left pc on the sub-op byte and
//! stopped the CPU; sst `dd 76`/`fd 76` 0/1000 on HEAD). The `dd 62` /
//! `fd 62` cases pin the register-direct cells the handoff named (LD
//! IYH,D / LD IXH,D — the handoff's "sets IY" reading swapped the corpus's
//! ix/iy rows; the goldens' own numbers are what these tests assert).
//!
//! Every case below is SingleStepTests case 0000 verbatim
//! (~/.cache/openloop/sst/z80/{dd,fd} {62,76}.json): the initial state,
//! the two program bytes and the expected final state are the goldens'.

use i8080_core::{Bus, Cpu, CpuKind, RegState};

/// A 64K RAM bus (no ports).
struct Ram(Vec<u8>);

impl Bus for Ram {
    fn read(&mut self, addr: u16) -> u8 {
        self.0[addr as usize]
    }
    fn write(&mut self, addr: u16, v: u8) {
        self.0[addr as usize] = v;
    }
}

/// sst case 0000 verbatim: set the golden's initial state, load its two
/// program bytes at the golden's pc, step once, return the state after.
fn step_case(st: RegState, code: &[u8]) -> (Cpu, Ram) {
    let mut ram = Ram(vec![0; 65536]);
    for (i, b) in code.iter().enumerate() {
        ram.0[(st.pc + i as u16) as usize] = *b;
    }
    let mut cpu = Cpu::with_kind(CpuKind::Z80);
    cpu.set_state(&st);
    cpu.step(&mut ram);
    (cpu, ram)
}

/// Every register the golden leaves alone, compared field by field.
fn check_untouched(st: RegState, want: RegState, what: &str) {
    for (name, got, exp) in [
        ("sp", u32::from(st.sp), u32::from(want.sp)),
        ("a", u32::from(st.a), u32::from(want.a)),
        ("f", u32::from(st.f), u32::from(want.f)),
        ("b", u32::from(st.b), u32::from(want.b)),
        ("c", u32::from(st.c), u32::from(want.c)),
        ("d", u32::from(st.d), u32::from(want.d)),
        ("e", u32::from(st.e), u32::from(want.e)),
        ("h", u32::from(st.h), u32::from(want.h)),
        ("l", u32::from(st.l), u32::from(want.l)),
        ("ix", u32::from(st.ix), u32::from(want.ix)),
        ("iy", u32::from(st.iy), u32::from(want.iy)),
    ] {
        assert_eq!(got, exp, "{what}: {name} untouched");
    }
}

/// sst "FD 76 0000": two-byte no-op — pc BEF4->BEF6, everything else the
/// golden's (sp 71D1, a 9A, b 2F, c DF, d 3F, e 1F, f 7A, h B9, l 6D,
/// ix 6A15, iy B99B all unchanged). Red on HEAD: the 8080 fallthrough ran
/// HALT and left pc on BEF5.
#[test]
fn fd_76_is_a_two_byte_noop() {
    let (cpu, mut ram) = step_case(
        RegState {
            pc: 0xBEF4,
            sp: 0x71D1,
            a: 0x9A,
            f: 0x7A,
            b: 0x2F,
            c: 0xDF,
            d: 0x3F,
            e: 0x1F,
            h: 0xB9,
            l: 0x6D,
            ix: 0x6A15,
            iy: 0xB99B,
        },
        &[0xFD, 0x76],
    );
    let st = cpu.get_state();
    assert_eq!(st.pc, 0xBEF6, "FD 76 advances pc by two (the golden's pc)");
    check_untouched(
        st,
        RegState {
            pc: 0,
            sp: 0x71D1,
            a: 0x9A,
            f: 0x7A,
            b: 0x2F,
            c: 0xDF,
            d: 0x3F,
            e: 0x1F,
            h: 0xB9,
            l: 0x6D,
            ix: 0x6A15,
            iy: 0xB99B,
        },
        "FD 76",
    );
    assert_eq!(ram.read(0xBEF5), 0x76, "the operand byte is never written");
}

/// sst "DD 76 0000": the same no-op under DD — pc 8FF4->8FF6 (36836->36838
/// in the golden), ix/iy and the rest untouched.
#[test]
fn dd_76_is_a_two_byte_noop() {
    let (cpu, _ram) = step_case(
        RegState {
            pc: 36836,
            sp: 7,
            a: 18,
            f: 50,
            b: 68,
            c: 229,
            d: 67,
            e: 9,
            h: 243,
            l: 100,
            ix: 21536,
            iy: 33029,
        },
        &[0xDD, 0x76],
    );
    let st = cpu.get_state();
    assert_eq!(st.pc, 36838, "DD 76 advances pc by two (the golden's pc)");
    check_untouched(
        st,
        RegState {
            pc: 0,
            sp: 7,
            a: 18,
            f: 50,
            b: 68,
            c: 229,
            d: 67,
            e: 9,
            h: 243,
            l: 100,
            ix: 21536,
            iy: 33029,
        },
        "DD 76",
    );
}

/// sst "FD 62 0000" (the handoff's death opcode): LD IYH,D — the golden's
/// iy D696->3F96 (iyh <- d=3F, iyl kept), ix 2A71 UNCHANGED (the handoff
/// read the corpus's two rows backwards), pc+2, sp unchanged. Green on
/// HEAD since the register-direct cells; pinned so the fallthrough never
/// comes back.
#[test]
fn fd_62_is_ld_iyh_d_not_a_jump() {
    let (cpu, mut ram) = step_case(
        RegState {
            pc: 19199,
            sp: 43313,
            a: 81,
            f: 236,
            b: 200,
            c: 13,
            d: 63,
            e: 51,
            h: 147,
            l: 250,
            ix: 10865,
            iy: 54934,
        },
        &[0xFD, 0x62],
    );
    let st = cpu.get_state();
    assert_eq!(st.pc, 19201, "FD 62 is two bytes, pc+2");
    assert_eq!(st.iy, 16278, "the golden's iy: iyh <- D (3F), iyl kept");
    assert_eq!(
        st.ix, 10865,
        "IX untouched — not a jump, not an index write"
    );
    assert_eq!(st.sp, 43313, "SP untouched");
    assert_eq!(ram.read(19199), 0xFD, "no memory traffic");
}

/// sst "DD 62 0000": LD IXH,D — ix 43CD->84CD (ixh <- d=84), iy unchanged,
/// pc+2. The pin for the DD side.
#[test]
fn dd_62_is_ld_ixh_d() {
    let (cpu, _ram) = step_case(
        RegState {
            pc: 44412,
            sp: 56057,
            a: 214,
            f: 7,
            b: 114,
            c: 110,
            d: 132,
            e: 120,
            h: 185,
            l: 32,
            ix: 17357,
            iy: 57506,
        },
        &[0xDD, 0x62],
    );
    let st = cpu.get_state();
    assert_eq!(st.pc, 44414, "DD 62 is two bytes, pc+2");
    assert_eq!(st.ix, 33997, "the golden's ix: ixh <- D (84), ixl kept");
    assert_eq!(st.iy, 57506, "IY untouched");
}

// ---- The wider fallthrough category: DD/FD + a documented NON-index
// sub-op. Real hardware ignores the prefix and runs SUB as a plain Z80
// opcode (sst goldens: DD C9 = RET, DD D9 = EXX, DD 01 = LD BC,nn,
// DD 80 = ADD A,B with Z80 flags, DD FB = EI, DD C7 = RST 0, DD 3D =
// DEC A). On HEAD the prefix fell through to the 8080 decode as a
// one-byte no-op, leaving SUB for the NEXT step — two instructions
// where the hardware has one, and the stream desyncs (the game's
// frame-8936 death). Every case is sst case 0000 verbatim.

/// sst "DD C9 0000": RET under the prefix — pop 0xD3AE from F3E7,
/// pc 0xD3AE, sp+2. Red on HEAD (pc stuck on the C9 byte). The stack
/// words are poked in (the golden's ram).
#[test]
fn dd_c9_is_ret() {
    let mut ram = Ram(vec![0; 65536]);
    ram.0[22863] = 0xDD;
    ram.0[22864] = 0xC9;
    ram.0[62439] = 0xAE;
    ram.0[62440] = 0xD3;
    let mut cpu = Cpu::with_kind(CpuKind::Z80);
    cpu.set_state(&RegState {
        pc: 22863,
        sp: 62439,
        a: 100,
        f: 131,
        b: 107,
        c: 43,
        d: 20,
        e: 6,
        h: 49,
        l: 206,
        ix: 41547,
        iy: 17121,
    });
    cpu.step(&mut ram);
    let st = cpu.get_state();
    assert_eq!(st.pc, 54190, "DD C9 = RET: pops the golden's 0xD3AE");
    assert_eq!(st.sp, 62441, "SP popped by two");
}

/// sst "DD D9 0000": EXX under the prefix — BC/DE/HL swap with the
/// alternate set. RegState cannot preset the alternate set, so the
/// golden's swapped values (1,20,188,145,255,0) are not reachable;
/// the observable half is asserted: the main set takes the (zero)
/// alternate — red on HEAD, where the prefix no-ops and the set stays.
#[test]
fn dd_d9_is_exx() {
    let (cpu, _ram) = step_case(
        RegState {
            pc: 6653,
            sp: 52180,
            a: 231,
            f: 67,
            b: 107,
            c: 179,
            d: 218,
            e: 44,
            h: 153,
            l: 180,
            ix: 6164,
            iy: 53057,
        },
        &[0xDD, 0xD9],
    );
    let st = cpu.get_state();
    assert_eq!(st.pc, 6655, "DD D9 is two bytes");
    assert_eq!(
        (st.b, st.c, st.d, st.e, st.h, st.l),
        (0, 0, 0, 0, 0, 0),
        "the main set took the zero alternate (EXX ran)"
    );
}

/// sst "DD 01 0000": LD BC,nn under the prefix — BC <- 597Dh (the
/// golden's bytes at 1092-1093), pc+3.
#[test]
fn dd_01_is_ld_bc_nn() {
    let (cpu, mut ram) = step_case(
        RegState {
            pc: 4240,
            sp: 15408,
            a: 136,
            f: 48,
            b: 214,
            c: 106,
            d: 82,
            e: 208,
            h: 82,
            l: 211,
            ix: 19300,
            iy: 26820,
        },
        &[0xDD, 0x01, 0x59, 0x7D],
    );
    let st = cpu.get_state();
    assert_eq!(st.pc, 4244, "DD 01 is three bytes");
    assert_eq!((st.b, st.c), (125, 89), "the golden's BC <- 597Dh");
    assert_eq!(ram.read(4242), 0x59, "the operand bytes stay put");
}

/// sst "DD 80 0000": ADD A,B under the prefix — Z80 ADD semantics
/// (a <- CF+B... the golden's A=F9+D6=CF, F=89), not the 8080's.
#[test]
fn dd_80_is_add_a_b_z80_flags() {
    let (cpu, _ram) = step_case(
        RegState {
            pc: 42204,
            sp: 23671,
            a: 249,
            f: 222,
            b: 214,
            c: 121,
            d: 97,
            e: 1,
            h: 188,
            l: 27,
            ix: 9247,
            iy: 46410,
        },
        &[0xDD, 0x80],
    );
    let st = cpu.get_state();
    assert_eq!(st.pc, 42206, "DD 80 is two bytes");
    assert_eq!(st.a, 207, "A <- A+B");
    assert_eq!(st.f, 137, "the golden's Z80 flag byte");
}

/// sst "DD FB 0000": EI under the prefix — pc+2 (the enable itself sets
/// IFF1 = IFF2 = 1 at once, per the corpus; tests/sst_fb_ei.rs pins the
/// flip-flops — this test pins the two-byte length).
#[test]
fn dd_fb_is_ei() {
    let (cpu, _ram) = step_case(
        RegState {
            pc: 37826,
            sp: 23477,
            a: 36,
            f: 29,
            b: 128,
            c: 86,
            d: 173,
            e: 67,
            h: 20,
            l: 100,
            ix: 24089,
            iy: 33927,
        },
        &[0xDD, 0xFB],
    );
    assert_eq!(cpu.get_state().pc, 37828, "DD FB is two bytes, pc+2");
}

/// sst "DD C7 0000": RST 0 under the prefix — push pc+2, jump to 0.
#[test]
fn dd_c7_is_rst_0() {
    let (cpu, mut ram) = step_case(
        RegState {
            pc: 6566,
            sp: 40210,
            a: 157,
            f: 194,
            b: 189,
            c: 163,
            d: 57,
            e: 3,
            h: 27,
            l: 124,
            ix: 10447,
            iy: 50404,
        },
        &[0xDD, 0xC7],
    );
    let st = cpu.get_state();
    assert_eq!(st.pc, 0, "RST 0 vectors to 0000h");
    assert_eq!(st.sp, 40208, "SP pushed by two");
    assert_eq!(ram.read(40208), 0xA8, "return address pushed (low: 19A8h)");
    assert_eq!(ram.read(40209), 0x19, "return address pushed (high)");
}

/// sst "DD 3D 0000": DEC A under the prefix (mod=00 — the prefix does
/// NOT reach it; IX untouched) — the golden's A 3F->3E, F CA->2A.
#[test]
fn dd_3d_is_dec_a() {
    let (cpu, _ram) = step_case(
        RegState {
            pc: 47225,
            sp: 1393,
            a: 63,
            f: 202,
            b: 34,
            c: 3,
            d: 49,
            e: 10,
            h: 4,
            l: 226,
            ix: 1887,
            iy: 11052,
        },
        &[0xDD, 0x3D],
    );
    let st = cpu.get_state();
    assert_eq!(st.pc, 47227, "DD 3D is two bytes");
    assert_eq!(st.a, 62, "A decremented");
    assert_eq!(st.f, 42, "the golden's flag byte");
    assert_eq!(st.ix, 1887, "IX untouched — not DEC IXL");
}
