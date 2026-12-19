//! TDD for the (suite ed b2) item: INIR takes the reference suite's
//! ONE-PASS rule, with the corpus's flag corrections.
//!
//! Ground truth: the SingleStepTests z80 corpus (`openloop sst --set z80
//! --op "ed b2"`, 1000 real-hardware cases) — every case runs exactly one
//! pass: the port byte (read at the ORIGINAL B:C) goes to (HL), HL += 1,
//! B -= 1, C is NOT written back, and the base flags come from
//! B-new/tmp2 (tmp2 = port data + (C+1), 8-bit-wrapped C, carry into
//! H and C). When the pass continues (B != 0) PC stays on the ED prefix
//! and X/Y = bits 11/13 of the prefix, with the generator's correction:
//! C=1 and N=1 -> PV ^= odd-parity((B-1)&7), H = (B&0x0F)==0; C=1 and
//! N=0 -> PV ^= odd-parity((B+1)&7), H = (B&0x0F)==0x0F; C=0 ->
//! PV ^= odd-parity(B&7) (H stays 0). When the pass terminates (B == 0)
//! PC advances to prefix+2 and X/Y = 0. Verified against all 1000 cases
//! (F, B, C, HL, PC, RAM) plus the generator source (SingleStepTests'
//! INIR/post_IN_O_R). On the old build INIR ran the FULL loop (B to 0,
//! PC+2) and read the port once per pass; the five cases below pin the
//! corpus's own ED B2 0000/0001/0007/002D/004B.

use i8080_core::{Bus, Cpu, CpuKind, RegState};

/// Flat 64K RAM plus the case's port list: `in_port16` records the
/// address and returns the corpus value (the adapter serves the same
/// `"ports"` array).
struct Ram {
    mem: [u8; 65_536],
    ports: Vec<(u16, u8)>,
    reads: Vec<u16>,
}

impl Bus for Ram {
    fn read(&mut self, addr: u16) -> u8 {
        self.mem[addr as usize]
    }
    fn write(&mut self, addr: u16, v: u8) {
        self.mem[addr as usize] = v;
    }
    fn in_port16(&mut self, port: u16) -> u8 {
        self.reads.push(port);
        self.ports
            .iter()
            .find(|(a, _)| *a == port)
            .map(|(_, v)| *v)
            .unwrap_or(0xFF)
    }
}

/// One corpus case: load the initial state, run exactly one instruction,
/// return the machine after it.
fn run_case(st: &RegState, ram: &[(u16, u8)], ports: &[(u16, u8)]) -> (Cpu, Ram) {
    let mut bus = Ram {
        mem: [0u8; 65_536],
        ports: ports.to_vec(),
        reads: Vec::new(),
    };
    for (addr, v) in ram {
        bus.mem[*addr as usize] = *v;
    }
    let mut cpu = Cpu::with_kind(CpuKind::Z80);
    cpu.set_state(st);
    cpu.step(&mut bus);
    (cpu, bus)
}

#[test]
fn ed_b2_continue_carry_no_n() {
    // Corpus "ED B2 0000": B=6D->6C, port 6D9D=76, C=9D (not written
    // back), tmp2 = 76 + 9E = 114 -> H=C=1, N=0. Continues (B != 0):
    // PC stays 7BE7, X=pc11=1, Y=pc13=1; N=0 -> PV ^= odd((6C+1)&7=5)
    // = 0, H = (6C&0F)==0F? no -> 0. Base P = even((114&7=4)^6C=68) = 1.
    // F' = 29.
    let st = RegState {
        pc: 0x7BE7,
        sp: 0x5BDC,
        a: 0x27,
        f: 0x74,
        b: 0x6D,
        c: 0x9D,
        d: 0xAA,
        e: 0x9D,
        h: 0x13,
        l: 0xB2,
        ix: 0x0A2E,
        iy: 0x5C93,
    };
    let ram = [(0x13B2u16, 0u8), (0x7BE7, 0xED), (0x7BE8, 0xB2)];
    let (cpu, bus) = run_case(&st, &ram, &[(0x6D9D, 0x76)]);
    let after = cpu.get_state();
    assert_eq!(after.pc, 0x7BE7, "continues: PC stays on the ED prefix");
    assert_eq!(after.f, 0x29, "INIR flags (X/Y from prefix, H=0, P=1)");
    assert_eq!(
        (after.b, after.c, after.h, after.l),
        (0x6C, 0x9D, 0x13, 0xB3)
    );
    assert_eq!(
        (after.a, after.d, after.e),
        (0x27, 0xAA, 0x9D),
        "A/D/E untouched"
    );
    assert_eq!(bus.reads, vec![0x6D9D], "one port read at the original BC");
    assert_eq!(bus.mem[0x13B2], 0x76, "port byte to (HL)");
}

#[test]
fn ed_b2_continue_no_carry() {
    // Corpus "ED B2 0001": B=32->31, port 3237=9A, tmp2 = 9A + 38 = D2
    // (no carry) -> H=C=0, N=1. Continues: PC stays 361D, X=pc11=0,
    // Y=pc13=1; C=0 -> PV ^= odd(31&7=1) = 1 flips base P=1 to 0.
    // F' = 22.
    let st = RegState {
        pc: 0x361D,
        sp: 0xA3B9,
        a: 0x81,
        f: 0x1B,
        b: 0x32,
        c: 0x37,
        d: 0x19,
        e: 0x6F,
        h: 0x42,
        l: 0xE9,
        ix: 0x6AAC,
        iy: 0x5892,
    };
    let ram = [(0x42E9u16, 0u8), (0x361D, 0xED), (0x361E, 0xB2)];
    let (cpu, bus) = run_case(&st, &ram, &[(0x3237, 0x9A)]);
    let after = cpu.get_state();
    assert_eq!(after.pc, 0x361D, "continues: PC stays on the ED prefix");
    assert_eq!(after.f, 0x22, "INIR flags (C=0 -> PV ^= odd(B&7))");
    assert_eq!(
        (after.b, after.c, after.h, after.l),
        (0x31, 0x37, 0x42, 0xEA)
    );
    assert_eq!(bus.reads, vec![0x3237]);
    assert_eq!(bus.mem[0x42E9], 0x9A);
}

#[test]
fn ed_b2_continue_carry_with_n() {
    // Corpus "ED B2 0007": B=FF->FE, port FFD8=AC, tmp2 = AC + D9 =
    // 185 -> H=C=1, N=1. Continues: PC stays 5F7E, X=pc11=1, Y=pc13=0;
    // N=1 -> PV ^= odd((FE-1)&7=5) = 0 (base P = even((185&7=5)^FE=FB)
    // = 0 stays), H = (FE&0F)==0? no -> 0. S=1, Z=0. F' = 8B.
    let st = RegState {
        pc: 0x5F7E,
        sp: 0xC927,
        a: 0xE5,
        f: 0x5D,
        b: 0xFF,
        c: 0xD8,
        d: 0x07,
        e: 0x97,
        h: 0xA0,
        l: 0x2C,
        ix: 0x1CE4,
        iy: 0xEF95,
    };
    let ram = [(0xA02Cu16, 0u8), (0x5F7E, 0xED), (0x5F7F, 0xB2)];
    let (cpu, bus) = run_case(&st, &ram, &[(0xFFD8, 0xAC)]);
    let after = cpu.get_state();
    assert_eq!(after.pc, 0x5F7E, "continues: PC stays on the ED prefix");
    assert_eq!(after.f, 0x8B, "INIR flags (N=1 branch, S=1)");
    assert_eq!(
        (after.b, after.c, after.h, after.l),
        (0xFE, 0xD8, 0xA0, 0x2D)
    );
    assert_eq!(bus.reads, vec![0xFFD8]);
    assert_eq!(bus.mem[0xA02C], 0xAC);
}

#[test]
fn ed_b2_terminates_b_zero() {
    // Corpus "ED B2 004B": B=1->0 terminates the repeat: PC = prefix+2
    // = B82B, X/Y = 0, H = C = 1 (tmp2 = C6 + D9 = 19F), N=1, Z=1,
    // base P = even((19F&7=7)^0) = 0. F' = 53.
    let st = RegState {
        pc: 0xB829,
        sp: 0xCF58,
        a: 0xAB,
        f: 0xC4,
        b: 0x01,
        c: 0xD8,
        d: 0x29,
        e: 0xD4,
        h: 0x33,
        l: 0x36,
        ix: 0xF1B6,
        iy: 0x7B1E,
    };
    let ram = [(0x3336u16, 0u8), (0xB829, 0xED), (0xB82A, 0xB2)];
    let (cpu, bus) = run_case(&st, &ram, &[(0x01D8, 0xC6)]);
    let after = cpu.get_state();
    assert_eq!(after.pc, 0xB82B, "terminates: PC advances past the prefix");
    assert_eq!(after.f, 0x53, "INIR flags (Z=1, H=C=1, X/Y=0)");
    assert_eq!(
        (after.b, after.c, after.h, after.l),
        (0x00, 0xD8, 0x33, 0x37)
    );
    assert_eq!(bus.reads, vec![0x01D8]);
    assert_eq!(bus.mem[0x3336], 0xC6);
}

#[test]
fn ed_b2_continue_c_register_wraps() {
    // Corpus "ED B2 002D": C=FF wraps to 00 (the 8-bit wrap matters —
    // FF + 1 is 00, not 100), port 2EFF=D1, tmp2 = D1 + 00 = D1 (no
    // carry) -> H=C=0, N=1. B=2E->2D continues: PC stays F390,
    // X=pc11=0, Y=pc13=1; PV ^= odd(2D&7=5) = 0, base P = even((D1&7
    // =1)^2D=2C) = 0. F' = 22.
    let st = RegState {
        pc: 0xF390,
        sp: 0x857C,
        a: 0x2F,
        f: 0x6E,
        b: 0x2E,
        c: 0xFF,
        d: 0xDD,
        e: 0xC0,
        h: 0x84,
        l: 0xE6,
        ix: 0x1E86,
        iy: 0xE430,
    };
    let ram = [(0x84E6u16, 0u8), (0xF390, 0xED), (0xF391, 0xB2)];
    let (cpu, bus) = run_case(&st, &ram, &[(0x2EFF, 0xD1)]);
    let after = cpu.get_state();
    assert_eq!(after.pc, 0xF390, "continues: PC stays on the ED prefix");
    assert_eq!(after.f, 0x22, "INIR flags (C wrapped to 00)");
    assert_eq!(
        (after.b, after.c, after.h, after.l),
        (0x2D, 0xFF, 0x84, 0xE7)
    );
    assert_eq!(bus.reads, vec![0x2EFF]);
    assert_eq!(bus.mem[0x84E6], 0xD1);
}
