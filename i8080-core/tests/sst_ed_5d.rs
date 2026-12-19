//! TDD for the (suite ed 5d) item: ED 5D is a RETN-family return on the
//! reference hardware.
//!
//! Ground truth: the SingleStepTests z80 corpus (`openloop sst --set z80
//! --op "ed 5d"`, 1000 real-hardware cases) — every case agrees ED 5D pops
//! PC from (SP) little-endian, SP += 2, copies IFF2 into IFF1, and leaves
//! every other register, flag and memory byte untouched (0 violations across
//! all 1000 cases; 465 of them have iff1 != iff2, which pins the
//! IFF1 <- IFF2 direction). The two cases below are the corpus's own
//! "ED 5D 0000" (iff1 0 -> 0) and "ED 5D 0001" (iff1 1 -> 0), asserted
//! against outside values. On the old build ED 5D fell to the ED catch-all
//! no-op (pc += 1 only).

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
fn ed_5d_pops_pc_and_copies_iff2_to_iff1() {
    // Corpus case "ED 5D 0000": [AD4C]=59 [AD4D]=0A -> PC=0A59, SP=AD4E;
    // iff1=0, iff2=0 -> iff1'=0; A/F/B..L/IX/IY/I/IM and RAM untouched.
    let st = RegState {
        pc: 0x4423,
        sp: 0xAD4C,
        a: 0x59,
        f: 0x00,
        b: 0x67,
        c: 0x0F,
        d: 0xDD,
        e: 0xC7,
        h: 0x19,
        l: 0x55,
        ix: 0xFE42,
        iy: 0x79AF,
    };
    let ram = [
        (0x4423u16, 0xEDu8),
        (0x4424, 0x5D),
        (0xAD4C, 0x59),
        (0xAD4D, 0x0A),
    ];
    let (cpu, bus) = run_case(&st, 0x32, false, false, 2, &ram);
    let after = cpu.get_state();
    assert_eq!(after.pc, 0x0A59, "ED 5D pops PC from (SP)");
    assert_eq!(after.sp, 0xAD4E, "ED 5D increments SP by 2");
    assert!(!cpu.int_enabled(), "IFF1 <- IFF2 (0 -> 0)");
    assert!(!cpu.iff2(), "IFF2 untouched");
    assert_eq!(after.f, 0x00, "flags untouched");
    assert_eq!(
        (after.a, after.b, after.c, after.d, after.e),
        (0x59, 0x67, 0x0F, 0xDD, 0xC7)
    );
    assert_eq!(
        (after.h, after.l, after.ix, after.iy),
        (0x19, 0x55, 0xFE42, 0x79AF)
    );
    assert_eq!(cpu.i(), 0x32, "I untouched");
    assert_eq!(cpu.im(), 2, "IM untouched");
    assert_eq!(bus.0[0xAD4C], 0x59, "RAM untouched");
    assert_eq!(bus.0[0x4423], 0xED);
}

#[test]
fn ed_5d_pops_pc_and_copies_iff2_to_iff1_down() {
    // Corpus case "ED 5D 0001": [DB07]=52 [DB08]=85 -> PC=8552, SP=DB09;
    // iff1=1, iff2=0 -> iff1'=0 (the other direction); IM=0 survives.
    let st = RegState {
        pc: 0xB350,
        sp: 0xDB07,
        a: 0x53,
        f: 0xDD,
        b: 0x27,
        c: 0x26,
        d: 0xED,
        e: 0x1E,
        h: 0x46,
        l: 0xCA,
        ix: 0xA0D2,
        iy: 0x1A7F,
    };
    let ram = [
        (0xB350u16, 0xEDu8),
        (0xB351, 0x5D),
        (0xDB07, 0x52),
        (0xDB08, 0x85),
    ];
    let (cpu, bus) = run_case(&st, 0xD2, true, false, 0, &ram);
    let after = cpu.get_state();
    assert_eq!(after.pc, 0x8552, "ED 5D pops PC from (SP)");
    assert_eq!(after.sp, 0xDB09, "ED 5D increments SP by 2");
    assert!(!cpu.int_enabled(), "IFF1 <- IFF2 (1 -> 0)");
    assert!(!cpu.iff2(), "IFF2 untouched");
    assert_eq!(after.f, 0xDD, "flags untouched");
    assert_eq!(after.a, 0x53, "A untouched");
    assert_eq!(cpu.im(), 0, "IM untouched");
    assert_eq!(cpu.i(), 0xD2, "I untouched");
    assert_eq!(bus.0[0xDB07], 0x52, "RAM untouched");
    assert_eq!(bus.0[0xB350], 0xED);
}
