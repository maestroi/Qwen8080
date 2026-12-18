//! M3a-2c-r3 — the ED 44h..7Ch step-8 family is NEG on the real Z80.
//!
//! Ground truth: the sst corpus (`openloop sst --set z80 --all --op "ed XX"`,
//! 1000 real-hardware cases per opcode) — ED 44/4C/54/5C/64/6C/74/7C all
//! compute A <- -A with NEG's flags (S/Z/Y/X from the result, H = the low
//! nibble of A borrows, P/V = A == 80h, N = 1, C = A != 0) in 8 T-states,
//! leaving every other register — including A' — untouched. The 8000 cases
//! admit no other rule (verified by exhaustive search over candidate flag
//! predictors). The ED prefix's catch-all must NOT fall through to the 8080
//! decode (0x7C = LD A,H there) and must NOT no-op: z80doc test 012 "NEG'"
//! (fixtures' tests.asm `.neg_`, expected CRC 6B734A21) walks all eight
//! opcodes, and the sweep only reaches that CRC if each negates A.

use i8080_core::{CpmBus, Cpu, CpuKind};

/// Load `setup + ed` at 0100h, step to the ED byte and one step past it;
/// returns (cpu after the ED instruction, its T-state count, the ED byte's
/// address).
fn run_ed(setup: &[u8], ed: &[u8]) -> (Cpu, u8, u16) {
    let ed_addr = 0x0100u16 + 3 + setup.len() as u16;
    let mut code = vec![0x31, 0x00, 0xFF]; // LXI SP,0FF00h
    code.extend_from_slice(setup);
    code.extend_from_slice(ed);
    code.extend_from_slice(&[0xC3, 0x00, 0x00]); // JMP 0000h: stop
    let mut bus = CpmBus::default();
    bus.load(&code);
    let mut cpu = Cpu::with_kind(CpuKind::Z80);
    cpu.set_pc(0x0100);
    let mut guard = 0u32;
    while cpu.pc() != ed_addr && guard < 100 {
        cpu.step(&mut bus);
        guard += 1;
    }
    assert_eq!(cpu.pc(), ed_addr, "never reached the ED byte");
    // Step through the whole 2-byte ED instruction: the fixed core
    // consumes ED+sub in one step; the old catch-all runs ED as an 8080
    // NOP and the sub-opcode as its 8080 meaning on the next step.
    let mut cyc = 0u8;
    let mut steps = 0;
    while cpu.pc() < ed_addr + 2 && steps < 3 {
        cyc = cyc.wrapping_add(cpu.step(&mut bus));
        steps += 1;
    }
    let after = cpu.get_state();
    assert_eq!(after.pc, ed_addr + 2, "pc past the sub-opcode");
    (cpu, cyc, ed_addr)
}

const MVI_H: u8 = 0x26;
const MVI_L: u8 = 0x2E;
const MVI_D: u8 = 0x16;
const MVI_E: u8 = 0x1E;
const MVI_B: u8 = 0x06;
const MVI_C: u8 = 0x0E;
const MVI_A: u8 = 0x3E;

#[test]
fn ed_7c_is_neg() {
    // sst "ED 7C 0001": A=50h -> B0h, flags -> A3h (input F irrelevant).
    let setup = [MVI_A, 0x50];
    let (cpu, cyc, _) = run_ed(&setup, &[0xED, 0x7C]);
    let st = cpu.get_state();
    assert_eq!(st.a, 0xB0, "ED 7C negates A (8080's LD A,H must not run)");
    assert_eq!(st.f, 0xA3, "ED 7C sets NEG's flags");
    assert_eq!(cyc, 8);
}

#[test]
fn ed_5c_is_neg() {
    // sst "ED 5C 0001": A=68h -> 98h, flags -> 9Bh.
    let setup = [MVI_A, 0x68];
    let (cpu, cyc, _) = run_ed(&setup, &[0xED, 0x5C]);
    let st = cpu.get_state();
    assert_eq!(st.a, 0x98, "ED 5C negates A (8080's LD E,H must not run)");
    assert_eq!(st.f, 0x9B, "ED 5C sets NEG's flags");
    assert_eq!(cyc, 8);
}

#[test]
fn ed_54_is_neg() {
    // sst "ED 54 0001": A=0Bh -> F5h, flags -> B3h.
    let setup = [MVI_A, 0x0B];
    let (cpu, cyc, _) = run_ed(&setup, &[0xED, 0x54]);
    let st = cpu.get_state();
    assert_eq!(st.a, 0xF5, "ED 54 negates A (8080's LD D,H must not run)");
    assert_eq!(st.f, 0xB3, "ED 54 sets NEG's flags");
    assert_eq!(cyc, 8);
}

#[test]
fn ed_7c_costs_8_tstates_and_one_byte() {
    // The real Z80's NEG-family visit is 8 T-states, one sub-byte.
    let setup = [MVI_A, 0x00];
    let (_, cyc, addr) = run_ed(&setup, &[0xED, 0x7C]);
    assert_eq!(cyc, 8, "an ED 44h..7Ch visit runs in 8 T-states");
    assert_eq!(addr, 0x0100 + 3 + setup.len() as u16);
}

#[test]
fn ed_64_6c_74_are_neg_too() {
    // sst cases: A=EC->14/F 13h, A=20->E0/A3h, A=59->A7/B3h; only A moves.
    for (sub, a, ra, fa) in [
        (0x64u8, 0xECu8, 0x14u8, 0x13u8),
        (0x6C, 0x20, 0xE0, 0xA3),
        (0x74, 0x59, 0xA7, 0xB3),
    ] {
        let setup = [
            MVI_B, 0x11, MVI_C, 0x22, MVI_D, 0x33, MVI_E, 0x44, MVI_H, 0x5A, MVI_L, 0xA5, MVI_A, a,
        ];
        let (cpu, cyc, _) = run_ed(&setup, &[0xED, sub]);
        let st = cpu.get_state();
        assert_eq!(st.a, ra, "ED {sub:02X} negates A");
        assert_eq!(st.f, fa, "ED {sub:02X} sets NEG's flags");
        assert_eq!(
            (st.b, st.c, st.d, st.e, st.h, st.l),
            (0x11, 0x22, 0x33, 0x44, 0x5A, 0xA5),
            "ED {sub:02X} leaves BCDEHL untouched"
        );
        assert_eq!(cyc, 8, "ED {sub:02X} runs in 8 T-states");
    }
}

#[test]
fn ed_4c_negates_main_a_not_a2() {
    // sst "ED 4C 0001": A=94h -> 6Ch, F -> 3Bh; A' (the manual's claim) is
    // NOT touched by real hardware. Seed A'=11h via EX AF,AF', read it back.
    let ed_addr = 0x0100u16 + 3 + 5; // LXI SP (3) + MVI_A/EX (3) + MVI_A (2)
    let code = [
        0x31, 0x00, 0xFF, // LXI SP,0FF00h
        MVI_A, 0x11, 0x08, // A <- 11h; EX AF,AF' (A' <- 11h, A <- old A')
        MVI_A, 0x94, // A <- 94h (A' stays 11h)
        0xED, 0x4C, // NEG'
        0x08, // EX AF,AF' (A <- A' = 11h if A' untouched)
        0xC3, 0x00, 0x00,
    ];
    let mut bus = CpmBus::default();
    bus.load(&code);
    let mut cpu = Cpu::with_kind(CpuKind::Z80);
    cpu.set_pc(0x0100);
    let mut guard = 0u32;
    while cpu.pc() != ed_addr && guard < 100 {
        cpu.step(&mut bus);
        guard += 1;
    }
    assert_eq!(cpu.pc(), ed_addr);
    cpu.step(&mut bus); // the ED 4C
    let st = cpu.get_state();
    assert_eq!(st.a, 0x6C, "ED 4C negates the main A");
    assert_eq!(st.f, 0x3B, "ED 4C sets NEG's flags");
    cpu.step(&mut bus); // EX AF,AF'
    assert_eq!(
        cpu.get_state().a,
        0x11,
        "ED 4C must not touch A' (real hardware negates A)"
    );
}
