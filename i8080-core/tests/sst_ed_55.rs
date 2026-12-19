//! TDD for the (suite ed 55) item: ED 55 is a RETN-family return on the
//! reference hardware.
//!
//! Ground truth: the SingleStepTests z80 corpus (`openloop sst --set z80
//! --op "ed 55"`, 1000 real-hardware cases) — every case agrees ED 55 pops
//! PC from (SP) little-endian, SP += 2, copies IFF2 into IFF1, and leaves
//! every other register, flag and memory byte untouched (verified 0
//! violations across all 1000 cases; 514 of them have iff1 != iff2, which
//! pins the IFF1 <- IFF2 direction). The two cases below are the corpus's
//! own "ED 55 0000" (iff1 1 -> 0) and "ED 55 0006" (iff1 0 -> 1), so both
//! directions of the IFF copy are asserted against outside values. On the
//! old build ED 55 fell to the ED catch-all no-op (pc += 1 only).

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
fn ed_55_pops_pc_and_copies_iff2_to_iff1_down() {
    // Corpus case "ED 55 0000": [69B2]=41 [69B3]=3C -> PC=3C41, SP=69B4;
    // iff1=1, iff2=0 -> iff1'=0; A/F/B..L/IX/IY/I/IM and RAM untouched.
    let st = RegState {
        pc: 0xCE47,
        sp: 0x69B2,
        a: 0x73,
        f: 0x37,
        b: 0xF5,
        c: 0xBA,
        d: 0x33,
        e: 0x2C,
        h: 0xA3,
        l: 0x18,
        ix: 0x61DB,
        iy: 0xA7AF,
    };
    let ram = [
        (0x69B2u16, 0x41u8),
        (0x69B3, 0x3C),
        (0xCE47, 0xED),
        (0xCE48, 0x55),
    ];
    let (cpu, bus) = run_case(&st, 0xCA, true, false, 0, &ram);
    let after = cpu.get_state();
    assert_eq!(after.pc, 0x3C41, "ED 55 pops PC from (SP)");
    assert_eq!(after.sp, 0x69B4, "ED 55 increments SP by 2");
    assert!(!cpu.int_enabled(), "IFF1 <- IFF2 (1 -> 0)");
    assert!(!cpu.iff2(), "IFF2 untouched");
    assert_eq!(after.f, 0x37, "flags untouched");
    assert_eq!(
        (after.a, after.b, after.c, after.d, after.e),
        (0x73, 0xF5, 0xBA, 0x33, 0x2C)
    );
    assert_eq!(
        (after.h, after.l, after.ix, after.iy),
        (0xA3, 0x18, 0x61DB, 0xA7AF)
    );
    assert_eq!(cpu.i(), 0xCA, "I untouched");
    assert_eq!(cpu.im(), 0, "IM untouched");
    assert_eq!(bus.0[0x69B2], 0x41, "RAM untouched");
    assert_eq!(bus.0[0xCE47], 0xED);
}

#[test]
fn ed_55_pops_pc_and_copies_iff2_to_iff1_up() {
    // Corpus case "ED 55 0006": [8BBB]=C4 [8BBC]=21 -> PC=21C4, SP=8BBD;
    // iff1=0, iff2=1 -> iff1'=1 (the other direction); IM=1 survives.
    let st = RegState {
        pc: 0xCC90,
        sp: 0x8BBB,
        a: 0x75,
        f: 0xFA,
        b: 0xF7,
        c: 0x4A,
        d: 0x41,
        e: 0xBE,
        h: 0x58,
        l: 0x5A,
        ix: 0x938B,
        iy: 0x0AAF,
    };
    let ram = [
        (0x8BBBu16, 0xC4u8),
        (0x8BBC, 0x21),
        (0xCC90, 0xED),
        (0xCC91, 0x55),
    ];
    let (cpu, bus) = run_case(&st, 0xB7, false, true, 1, &ram);
    let after = cpu.get_state();
    assert_eq!(after.pc, 0x21C4, "ED 55 pops PC from (SP)");
    assert_eq!(after.sp, 0x8BBD, "ED 55 increments SP by 2");
    assert!(cpu.int_enabled(), "IFF1 <- IFF2 (0 -> 1)");
    assert!(cpu.iff2(), "IFF2 untouched");
    assert_eq!(after.f, 0xFA, "flags untouched");
    assert_eq!(after.a, 0x75, "A untouched");
    assert_eq!(cpu.im(), 1, "IM untouched");
    assert_eq!(cpu.i(), 0xB7, "I untouched");
    assert_eq!(bus.0[0x8BBB], 0xC4, "RAM untouched");
    assert_eq!(bus.0[0xCC90], 0xED);
}
