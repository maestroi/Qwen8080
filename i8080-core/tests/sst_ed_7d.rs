//! TDD for the (suite ed 7d) item: ED 7D is a RETN-family return on the
//! reference hardware.
//!
//! Ground truth: the SingleStepTests z80 corpus (`openloop sst --set z80
//! --op "ed 7d"`, 1000 real-hardware cases) — every case agrees ED 7D pops
//! PC from (SP) little-endian, SP += 2, copies IFF2 into IFF1, and leaves
//! every other register, flag and memory byte untouched (0 violations across
//! all 1000 cases, re-mined this session; the two cases below are the
//! corpus's own "ED 7D 0000" (iff1 0 -> 1) and "ED 7D 0003" (iff1 1 -> 0),
//! asserted against outside values). On the old build ED 7D fell to the ED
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
fn ed_7d_pops_pc_and_copies_iff2_to_iff1() {
    // Corpus case "ED 7D 0000": [E2E2]=62 [E2E3]=C0 -> PC=C062, SP=E2E4;
    // iff1=0, iff2=1 -> iff1'=1; A/F/B..L/IX/IY/I/IM and RAM untouched.
    let st = RegState {
        pc: 0xAA06,
        sp: 0xE2E2,
        a: 0xAC,
        f: 0x71,
        b: 0xF2,
        c: 0x30,
        d: 0xAF,
        e: 0x9D,
        h: 0xF7,
        l: 0x57,
        ix: 0x4379,
        iy: 0x84E9,
    };
    let ram = [
        (0xAA06u16, 0xEDu8),
        (0xAA07, 0x7D),
        (0xE2E2, 0x62),
        (0xE2E3, 0xC0),
    ];
    let (cpu, bus) = run_case(&st, 0x49, false, true, 1, &ram);
    let after = cpu.get_state();
    assert_eq!(after.pc, 0xC062, "ED 7D pops PC from (SP)");
    assert_eq!(after.sp, 0xE2E4, "ED 7D increments SP by 2");
    assert!(cpu.int_enabled(), "IFF1 <- IFF2 (0 -> 1)");
    assert!(cpu.iff2(), "IFF2 untouched");
    assert_eq!(after.f, 0x71, "flags untouched");
    assert_eq!(
        (after.a, after.b, after.c, after.d, after.e),
        (0xAC, 0xF2, 0x30, 0xAF, 0x9D)
    );
    assert_eq!(
        (after.h, after.l, after.ix, after.iy),
        (0xF7, 0x57, 0x4379, 0x84E9)
    );
    assert_eq!(cpu.i(), 0x49, "I untouched");
    assert_eq!(cpu.im(), 1, "IM untouched");
    assert_eq!(bus.0[0xE2E2], 0x62, "RAM untouched");
    assert_eq!(bus.0[0xAA06], 0xED);
}

#[test]
fn ed_7d_pops_pc_and_copies_iff2_to_iff1_down() {
    // Corpus case "ED 7D 0003": [6309]=A9 [630A]=26 -> PC=26A9, SP=630B;
    // iff1=1, iff2=0 -> iff1'=0 (the other direction); IM=2 survives.
    let st = RegState {
        pc: 0x6967,
        sp: 0x6309,
        a: 0xF9,
        f: 0x5E,
        b: 0xB1,
        c: 0xD9,
        d: 0x38,
        e: 0x70,
        h: 0x50,
        l: 0xB5,
        ix: 0x6601,
        iy: 0x706F,
    };
    let ram = [
        (0x6967u16, 0xEDu8),
        (0x6968, 0x7D),
        (0x6309, 0xA9),
        (0x630A, 0x26),
    ];
    let (cpu, bus) = run_case(&st, 0xFF, true, false, 2, &ram);
    let after = cpu.get_state();
    assert_eq!(after.pc, 0x26A9, "ED 7D pops PC from (SP)");
    assert_eq!(after.sp, 0x630B, "ED 7D increments SP by 2");
    assert!(!cpu.int_enabled(), "IFF1 <- IFF2 (1 -> 0)");
    assert!(!cpu.iff2(), "IFF2 untouched");
    assert_eq!(after.f, 0x5E, "flags untouched");
    assert_eq!(after.a, 0xF9, "A untouched");
    assert_eq!(cpu.im(), 2, "IM untouched");
    assert_eq!(cpu.i(), 0xFF, "I untouched");
    assert_eq!(bus.0[0x6309], 0xA9, "RAM untouched");
    assert_eq!(bus.0[0x6967], 0xED);
}
