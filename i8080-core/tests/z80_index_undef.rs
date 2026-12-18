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
