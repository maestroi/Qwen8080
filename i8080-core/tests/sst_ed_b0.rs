//! TDD for the (suite ed b0) item: the reference suite's repeat-family rule.
//!
//! Ground truth: the SingleStepTests z80 corpora (`openloop sst --set z80
//! --op "ed b0"` and siblings) — the rule below holds with 0 violations over
//! all 4000 cases of ed b0/b1/b8/b9 (re-mined this session):
//!
//! - a repeat executes ONE pass per execution (DE/HL step by one, BC -= 1,
//!   the byte moved/copied) — never a full loop to BC = 0;
//! - PC stays on the ED prefix while the repeat continues, and advances to
//!   prefix+2 only when the repeat terminates on that pass (CPIR/CPDR: a
//!   match sets Z; LDIR/LDDR: BC = 0 after the decrement — the BC-end of a
//!   move never appears in the corpora, so the suite cannot arbitrate it);
//! - X/Y = bit 11 / bit 13 of the prefix address while the repeat continues,
//!   and both 0 when a compare matched (the 3 ED B1 match cases).
//!
//! The old build ran the full repeat loop (BC -> 0, 65536 passes at BC = 0)
//! with PC += 2 and hardware X/Y (bits 3/1 of A+byte) — the first case
//! "ED B0 0000" answered pc 0x2D27, BC 0, DE 0xF43E, HL 0x6965, f 0x20.
//!
//! Expected values below are the corpora's own (external reference), cases
//! "ED B0 0000" / "ED B0 0001" (repeat continues) and "ED B1 026F" (match
//! terminates the compare repeat).

use i8080_core::{Bus, Cpu, CpuKind, RegState};

/// Flat 64K RAM bus — enough for the corpus cases' code and data bytes.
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
fn ed_b0_moves_one_byte_and_freezes_pc_on_the_prefix() {
    // Corpus case "ED B0 0000": LDIR at 0x2D25, BC=0x98EA, DE=0x5B54,
    // HL=0xD07B ([0xD07B]=0x89, [0x5B54]=0x00). One pass: the byte moves,
    // DE/HL step, BC -= 1; the repeat continues, so PC stays on the prefix
    // 0x2D25 and X/Y = bits 11/13 of 0x2D25 = 1/1 -> f = 0x2C (Y,X,P;
    // S/Z/C untouched from 0x22, H=N=0).
    let st = RegState {
        pc: 0x2D25,
        sp: 0x0FC9,
        a: 0xB2,
        f: 0x22,
        b: 0x98,
        c: 0xEA,
        d: 0x5B,
        e: 0x54,
        h: 0xD0,
        l: 0x7B,
        ix: 0x0BBB,
        iy: 0xF96E,
    };
    let ram = [
        (0x2D25u16, 0xEDu8),
        (0x2D26, 0xB0),
        (0x5B54, 0x00),
        (0xD07B, 0x89),
    ];
    let (cpu, bus) = run_case(&st, 0x74, true, false, 2, &ram);
    let after = cpu.get_state();
    assert_eq!(after.pc, 0x2D25, "PC stays on the ED prefix");
    assert_eq!(after.b, 0x98);
    assert_eq!(after.c, 0xE9, "BC -= 1 (one pass)");
    assert_eq!(after.d, 0x5B);
    assert_eq!(after.e, 0x55, "DE stepped");
    assert_eq!(after.h, 0xD0);
    assert_eq!(after.l, 0x7C, "HL stepped");
    assert_eq!(after.f, 0x2C, "f: Y,X,P set; S/Z/C kept; H=N=0");
    assert_eq!(bus.0[0x5B54], 0x89, "the byte moved");
    assert_eq!(bus.0[0xD07B], 0x89, "source untouched");
}

#[test]
fn ed_b0_second_case_keeps_s_z_and_clears_x() {
    // Corpus case "ED B0 0001": LDIR at 0x11D4, BC=0xD0E4, DE=0x5780,
    // HL=0x5D41 ([0x5D41]=0x2E, [0x5780]=0x00), f=0xDC (S=Z=1, X=H=1, P=1).
    // One pass: X/Y = bits 11/13 of 0x11D4 = 0/0; f' = 0xC4 (S,Z kept,
    // H=N=0, P=1 since BC != 0, C kept). PC frozen at 0x11D4.
    let st = RegState {
        pc: 0x11D4,
        sp: 0x7B67,
        a: 0xDE,
        f: 0xDC,
        b: 0xD0,
        c: 0xE4,
        d: 0x57,
        e: 0x80,
        h: 0x5D,
        l: 0x41,
        ix: 0x8E5C,
        iy: 0x6F58,
    };
    let ram = [
        (0x11D4u16, 0xEDu8),
        (0x11D5, 0xB0),
        (0x5780, 0x00),
        (0x5D41, 0x2E),
    ];
    let (cpu, bus) = run_case(&st, 0x5C, false, true, 1, &ram);
    let after = cpu.get_state();
    assert_eq!(after.pc, 0x11D4, "PC stays on the ED prefix");
    assert_eq!(after.c, 0xE3);
    assert_eq!(after.e, 0x81);
    assert_eq!(after.l, 0x42);
    assert_eq!(after.f, 0xC4, "S/Z kept, X/H cleared, P=1, N=C=0");
    assert_eq!(bus.0[0x5780], 0x2E, "the byte moved");
    assert_eq!(bus.0[0x5D41], 0x2E, "source untouched");
}

#[test]
fn ed_b1_match_terminates_the_repeat_and_advances_pc() {
    // Corpus case "ED B1 026F": CPIR at 0xAE12, A=0xCC, [HL=0x0E60]=0xCC —
    // the compare matches, so the pass terminates the repeat: PC advances to
    // 0xAE14 and X/Y = 0/0; f' = 0x46 (Z=1, P=1 since BC=0x334E != 0, N=1;
    // H=0 (no borrow out of bit 3), S=0, C kept 0); BC -= 1, HL steps, DE
    // untouched, RAM untouched.
    let st = RegState {
        pc: 0xAE12,
        sp: 0xB1AC,
        a: 0xCC,
        f: 0xD0,
        b: 0x33,
        c: 0x4F,
        d: 0xB6,
        e: 0xC7,
        h: 0x0E,
        l: 0x60,
        ix: 0x1234,
        iy: 0x5678,
    };
    let ram = [(0x0E60u16, 0xCCu8), (0xAE12, 0xED), (0xAE13, 0xB1)];
    let (cpu, bus) = run_case(&st, 0x00, true, false, 1, &ram);
    let after = cpu.get_state();
    assert_eq!(after.pc, 0xAE14, "a match terminates: PC += 2");
    assert_eq!(after.c, 0x4E);
    assert_eq!(after.l, 0x61);
    assert_eq!(
        after.f, 0x46,
        "Z,P,N set; X=Y=0 on a match; H=0; S=0; C kept"
    );
    assert_eq!(bus.0[0x0E60], 0xCC, "RAM untouched");
}
