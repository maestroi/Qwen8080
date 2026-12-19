//! TDD for the (suite ed 65) item: ED 65 is a RETN-family return on the
//! reference hardware.
//!
//! Ground truth: the SingleStepTests z80 corpus (`openloop sst --set z80
//! --op "ed 65"`, 1000 real-hardware cases) — every case agrees ED 65 pops
//! PC from (SP) little-endian, SP += 2, copies IFF2 into IFF1, and leaves
//! every other register, flag and memory byte untouched (0 violations across
//! all 1000 cases; 495 of them have iff1 != iff2, which pins the
//! IFF1 <- IFF2 direction). The two cases below are the corpus's own
//! "ED 65 0000" (iff1 0 -> 0) and "ED 65 0009" (iff1 1 -> 0), asserted
//! against outside values. On the old build ED 65 fell to the ED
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
fn ed_65_pops_pc_and_copies_iff2_to_iff1() {
    // Corpus case "ED 65 0000": [9D2C]=F1 [9D2D]=84 -> PC=84F1, SP=9D2E;
    // iff1=0, iff2=0 -> iff1'=0; A/F/B..L/IX/IY/I/IM and RAM untouched.
    let st = RegState {
        pc: 0x9EDB,
        sp: 0x9D2C,
        a: 0xD9,
        f: 0x17,
        b: 0x9D,
        c: 0x10,
        d: 0x29,
        e: 0x87,
        h: 0xE7,
        l: 0x74,
        ix: 0x2EBB,
        iy: 0xCCCA,
    };
    let ram = [
        (0x9EDBu16, 0xEDu8),
        (0x9EDC, 0x65),
        (0x9D2C, 0xF1),
        (0x9D2D, 0x84),
    ];
    let (cpu, bus) = run_case(&st, 0x94, false, false, 1, &ram);
    let after = cpu.get_state();
    assert_eq!(after.pc, 0x84F1, "ED 65 pops PC from (SP)");
    assert_eq!(after.sp, 0x9D2E, "ED 65 increments SP by 2");
    assert!(!cpu.int_enabled(), "IFF1 <- IFF2 (0 -> 0)");
    assert!(!cpu.iff2(), "IFF2 untouched");
    assert_eq!(after.f, 0x17, "flags untouched");
    assert_eq!(
        (after.a, after.b, after.c, after.d, after.e),
        (0xD9, 0x9D, 0x10, 0x29, 0x87)
    );
    assert_eq!(
        (after.h, after.l, after.ix, after.iy),
        (0xE7, 0x74, 0x2EBB, 0xCCCA)
    );
    assert_eq!(cpu.i(), 0x94, "I untouched");
    assert_eq!(cpu.im(), 1, "IM untouched");
    assert_eq!(bus.0[0x9D2C], 0xF1, "RAM untouched");
    assert_eq!(bus.0[0x9EDB], 0xED);
}

#[test]
fn ed_65_pops_pc_and_copies_iff2_to_iff1_down() {
    // Corpus case "ED 65 0009": [A5DD]=DA [A5DE]=23 -> PC=23DA, SP=A5DF;
    // iff1=1, iff2=0 -> iff1'=0 (the other direction); IM=2 survives.
    let st = RegState {
        pc: 0xB6F7,
        sp: 0xA5DD,
        a: 0x25,
        f: 0xA2,
        b: 0x26,
        c: 0x77,
        d: 0x64,
        e: 0xF6,
        h: 0x34,
        l: 0x93,
        ix: 0xEDCB,
        iy: 0xCF23,
    };
    let ram = [
        (0xB6F7u16, 0xEDu8),
        (0xB6F8, 0x65),
        (0xA5DD, 0xDA),
        (0xA5DE, 0x23),
    ];
    let (cpu, bus) = run_case(&st, 0x7D, true, false, 2, &ram);
    let after = cpu.get_state();
    assert_eq!(after.pc, 0x23DA, "ED 65 pops PC from (SP)");
    assert_eq!(after.sp, 0xA5DF, "ED 65 increments SP by 2");
    assert!(!cpu.int_enabled(), "IFF1 <- IFF2 (1 -> 0)");
    assert!(!cpu.iff2(), "IFF2 untouched");
    assert_eq!(after.f, 0xA2, "flags untouched");
    assert_eq!(after.a, 0x25, "A untouched");
    assert_eq!(cpu.im(), 2, "IM untouched");
    assert_eq!(cpu.i(), 0x7D, "I untouched");
    assert_eq!(bus.0[0xA5DD], 0xDA, "RAM untouched");
    assert_eq!(bus.0[0xB6F7], 0xED);
}
