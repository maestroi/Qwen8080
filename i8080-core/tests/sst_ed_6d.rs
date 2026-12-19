//! TDD for the (suite ed 6d) item: ED 6D is a RETN-family return on the
//! reference hardware.
//!
//! Ground truth: the SingleStepTests z80 corpus (`openloop sst --set z80
//! --op "ed 6d"`, 1000 real-hardware cases) — every case agrees ED 6D pops
//! PC from (SP) little-endian, SP += 2, copies IFF2 into IFF1, and leaves
//! every other register, flag and memory byte untouched (0 violations across
//! all 1000 cases, re-mined this session; the two cases below are the
//! corpus's own "ED 6D 0000" (iff1 0 -> 0) and "ED 6D 0002" (iff1 0 -> 1),
//! asserted against outside values). On the old build ED 6D fell to the ED
//! catch-all no-op (pc += 1 only).

use i8080_core::{Bus, Cpu, CpuKind, RegState};

/// Flat 64K RAM bus — enough for the corpus cases' code and stack bytes.
struct Ram([u8; 65_536]);

impl Bus for Ram {
    fn read(&mut self, addr: u16) -> u8 {
        self.0[addr as usize]
    }
    fn write(&mut self, addr: u16, v: u8) {
        self.0[addr as usize] = v;
    }
}

/// One corpus case: load the initial state, run exactly one instruction,
/// return the machine after it.
fn run_case(st: &RegState, i: u8, iff1: bool, iff2: bool, im: u8, ram: &[(u16, u8)]) -> (Cpu, Ram) {
    let mut bus = Ram([0u8; 65_536]);
    for (addr, v) in ram {
        bus.0[*addr as usize] = *v;
    }
    let mut cpu = Cpu::with_kind(CpuKind::Z80);
    cpu.set_state(st);
    cpu.set_i(i);
    cpu.set_int_on(iff1);
    cpu.set_iff2(iff2);
    cpu.set_im(im);
    cpu.step(&mut bus);
    (cpu, bus)
}

#[test]
fn ed_6d_pops_pc_and_copies_iff2_to_iff1() {
    // Corpus case "ED 6D 0000": [3EE6]=B4 [3EE7]=56 -> PC=56B4, SP=3EE8;
    // iff1=0, iff2=0 -> iff1'=0; A/F/B..L/IX/IY/I/IM and RAM untouched.
    let st = RegState {
        pc: 0x33EC,
        sp: 0x3EE6,
        a: 0x67,
        f: 0xAA,
        b: 0xC8,
        c: 0x0A,
        d: 0xC4,
        e: 0xE9,
        h: 0xAA,
        l: 0x15,
        ix: 0xFFDC,
        iy: 0xD332,
    };
    let ram = [
        (0x33ECu16, 0xEDu8),
        (0x33ED, 0x6D),
        (0x3EE6, 0xB4),
        (0x3EE7, 0x56),
    ];
    let (cpu, bus) = run_case(&st, 0x23, false, false, 2, &ram);
    let after = cpu.get_state();
    assert_eq!(after.pc, 0x56B4, "ED 6D pops PC from (SP)");
    assert_eq!(after.sp, 0x3EE8, "ED 6D increments SP by 2");
    assert!(!cpu.int_enabled(), "IFF1 <- IFF2 (0 -> 0)");
    assert!(!cpu.iff2(), "IFF2 untouched");
    assert_eq!(after.f, 0xAA, "flags untouched");
    assert_eq!(
        (after.a, after.b, after.c, after.d, after.e),
        (0x67, 0xC8, 0x0A, 0xC4, 0xE9)
    );
    assert_eq!(
        (after.h, after.l, after.ix, after.iy),
        (0xAA, 0x15, 0xFFDC, 0xD332)
    );
    assert_eq!(cpu.i(), 0x23, "I untouched");
    assert_eq!(cpu.im(), 2, "IM untouched");
    assert_eq!(bus.0[0x3EE6], 0xB4, "RAM untouched");
    assert_eq!(bus.0[0x33EC], 0xED);
}

#[test]
fn ed_6d_pops_pc_and_copies_iff2_to_iff1_up() {
    // Corpus case "ED 6D 0002": [2439]=11 [243A]=4A -> PC=4A11, SP=243B;
    // iff1=0, iff2=1 -> iff1'=1 (the other direction); IM=0 survives.
    let st = RegState {
        pc: 0xB8EB,
        sp: 0x2439,
        a: 0x9A,
        f: 0x43,
        b: 0xE6,
        c: 0xEF,
        d: 0x1F,
        e: 0x83,
        h: 0x37,
        l: 0xE8,
        ix: 0xE2A3,
        iy: 0x16F3,
    };
    let ram = [
        (0x2439u16, 0x11u8),
        (0x243A, 0x4A),
        (0xB8EB, 0xED),
        (0xB8EC, 0x6D),
    ];
    let (cpu, bus) = run_case(&st, 0xE5, false, true, 0, &ram);
    let after = cpu.get_state();
    assert_eq!(after.pc, 0x4A11, "ED 6D pops PC from (SP)");
    assert_eq!(after.sp, 0x243B, "ED 6D increments SP by 2");
    assert!(cpu.int_enabled(), "IFF1 <- IFF2 (0 -> 1)");
    assert!(cpu.iff2(), "IFF2 untouched");
    assert_eq!(after.f, 0x43, "flags untouched");
    assert_eq!(after.a, 0x9A, "A untouched");
    assert_eq!(cpu.im(), 0, "IM untouched");
    assert_eq!(cpu.i(), 0xE5, "I untouched");
    assert_eq!(bus.0[0x2439], 0x11, "RAM untouched");
    assert_eq!(bus.0[0xB8EB], 0xED);
}
