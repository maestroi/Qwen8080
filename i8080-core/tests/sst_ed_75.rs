//! TDD for the (suite ed 75) item: ED 75 is a RETN-family return on the
//! reference hardware.
//!
//! Ground truth: the SingleStepTests z80 corpus (`openloop sst --set z80
//! --op "ed 75"`, 1000 real-hardware cases) — every case agrees ED 75 pops
//! PC from (SP) little-endian, SP += 2, copies IFF2 into IFF1, and leaves
//! every other register, flag and memory byte untouched (0 violations across
//! all 1000 cases, re-mined this session; the two cases below are the
//! corpus's own "ED 75 0000" (iff1 0 -> 1) and "ED 75 0004" (iff1 1 -> 0),
//! asserted against outside values). On the old build ED 75 fell to the ED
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
fn ed_75_pops_pc_and_copies_iff2_to_iff1() {
    // Corpus case "ED 75 0000": [519]=24 [51A]=80 -> PC=8024, SP=51B;
    // iff1=0, iff2=1 -> iff1'=1; A/F/B..L/IX/IY/I/IM and RAM untouched.
    let st = RegState {
        pc: 0x10B6,
        sp: 0x0519,
        a: 0xD5,
        f: 0xA6,
        b: 0x1F,
        c: 0x34,
        d: 0xF8,
        e: 0x93,
        h: 0xC2,
        l: 0xBA,
        ix: 0x0B66,
        iy: 0x1964,
    };
    let ram = [
        (0x10B6u16, 0xEDu8),
        (0x10B7, 0x75),
        (0x0519, 0x24),
        (0x051A, 0x80),
    ];
    let (cpu, bus) = run_case(&st, 0xEC, false, true, 2, &ram);
    let after = cpu.get_state();
    assert_eq!(after.pc, 0x8024, "ED 75 pops PC from (SP)");
    assert_eq!(after.sp, 0x051B, "ED 75 increments SP by 2");
    assert!(cpu.int_enabled(), "IFF1 <- IFF2 (0 -> 1)");
    assert!(cpu.iff2(), "IFF2 untouched");
    assert_eq!(after.f, 0xA6, "flags untouched");
    assert_eq!(
        (after.a, after.b, after.c, after.d, after.e),
        (0xD5, 0x1F, 0x34, 0xF8, 0x93)
    );
    assert_eq!(
        (after.h, after.l, after.ix, after.iy),
        (0xC2, 0xBA, 0x0B66, 0x1964)
    );
    assert_eq!(cpu.i(), 0xEC, "I untouched");
    assert_eq!(cpu.im(), 2, "IM untouched");
    assert_eq!(bus.0[0x0519], 0x24, "RAM untouched");
    assert_eq!(bus.0[0x10B6], 0xED);
}

#[test]
fn ed_75_pops_pc_and_copies_iff2_to_iff1_down() {
    // Corpus case "ED 75 0004": [786D]=8A [786E]=0D -> PC=0D8A, SP=786F;
    // iff1=1, iff2=0 -> iff1'=0 (the other direction); IM=1 survives.
    let st = RegState {
        pc: 0xC429,
        sp: 0x786D,
        a: 0x3A,
        f: 0x4A,
        b: 0xD4,
        c: 0xB7,
        d: 0x11,
        e: 0x08,
        h: 0xF7,
        l: 0x7F,
        ix: 0x1275,
        iy: 0x3AFA,
    };
    let ram = [
        (0xC429u16, 0xEDu8),
        (0xC42A, 0x75),
        (0x786D, 0x8A),
        (0x786E, 0x0D),
    ];
    let (cpu, bus) = run_case(&st, 0x88, true, false, 1, &ram);
    let after = cpu.get_state();
    assert_eq!(after.pc, 0x0D8A, "ED 75 pops PC from (SP)");
    assert_eq!(after.sp, 0x786F, "ED 75 increments SP by 2");
    assert!(!cpu.int_enabled(), "IFF1 <- IFF2 (1 -> 0)");
    assert!(!cpu.iff2(), "IFF2 untouched");
    assert_eq!(after.f, 0x4A, "flags untouched");
    assert_eq!(after.a, 0x3A, "A untouched");
    assert_eq!(cpu.im(), 1, "IM untouched");
    assert_eq!(cpu.i(), 0x88, "I untouched");
    assert_eq!(bus.0[0x786D], 0x8A, "RAM untouched");
    assert_eq!(bus.0[0xC429], 0xED);
}
