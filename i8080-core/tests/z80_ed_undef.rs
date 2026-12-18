//! M3a-2c-r3 — undefined ED sub-opcodes are no-ops on the real Z80.
//!
//! The ED prefix's catch-all must NOT fall through to the 8080 decode:
//! on the 8080, 0x7C = LD A,H, 0x5C = LD E,H and 0x54 = LD D,H, so a
//! fall-through corrupts A/E/D (and the T-state count). Ground truth:
//! z80doc test 012 "NEG'" (fixtures' tests.asm `.neg_`, expected CRC
//! 6B734A21 in its `crcs` line) — the z80doc harness's opcode sweep
//! (idea.asm `.loop`) walks ED 7C/74/6C/64/5C/54 before ED 4C/44, and
//! the real machine leaves every register untouched on those visits, so
//! the sweep can only reach 6B734A21 if they no-op in 8 T-states.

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
    let before = cpu.get_state();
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
    assert_eq!(before.f, after.f, "a no-op ED visit must not touch flags");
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
fn ed_7c_is_a_noop_a_unchanged() {
    // 8080's 0x7C is LD A,H — the fall-through would set A <- 0xAB.
    let setup = [MVI_H, 0xAB, MVI_A, 0x12];
    let (cpu, cyc, _) = run_ed(&setup, &[0xED, 0x7C]);
    let st = cpu.get_state();
    assert_eq!(st.a, 0x12, "ED 7C must not load A from H");
    assert_eq!(st.h, 0xAB);
    assert_eq!(cyc, 8);
}

#[test]
fn ed_5c_is_a_noop_e_unchanged() {
    // 8080's 0x5C is LD E,H — the fall-through would set E <- 0xCD.
    let setup = [MVI_H, 0xCD, MVI_E, 0x34];
    let (cpu, cyc, _) = run_ed(&setup, &[0xED, 0x5C]);
    let st = cpu.get_state();
    assert_eq!(st.e, 0x34, "ED 5C must not load E from H");
    assert_eq!(st.h, 0xCD);
    assert_eq!(cyc, 8);
}

#[test]
fn ed_54_is_a_noop_d_unchanged() {
    // 8080's 0x54 is LD D,H — the fall-through would set D <- 0x99.
    let setup = [MVI_H, 0x99, MVI_D, 0x77];
    let (cpu, cyc, _) = run_ed(&setup, &[0xED, 0x54]);
    let st = cpu.get_state();
    assert_eq!(st.d, 0x77, "ED 54 must not load D from H");
    assert_eq!(st.h, 0x99);
    assert_eq!(cyc, 8);
}

#[test]
fn ed_7c_costs_8_tstates_and_one_byte() {
    // The real Z80's undefined-ED visit is 8 T-states, one byte.
    let setup = [MVI_A, 0x00];
    let (_, cyc, addr) = run_ed(&setup, &[0xED, 0x7C]);
    assert_eq!(cyc, 8, "an undefined ED sub-opcode no-ops in 8 T-states");
    assert_eq!(addr, 0x0100 + 3 + setup.len() as u16);
}

#[test]
fn ed_64_6c_74_noops_leave_every_register() {
    // The NEG' sweep also walks ED 64/6C/74; every register must survive.
    for sub in [0x64u8, 0x6C, 0x74] {
        let setup = [
            MVI_B, 0x11, MVI_C, 0x22, MVI_D, 0x33, MVI_E, 0x44, MVI_H, 0x5A, MVI_L, 0xA5, MVI_A,
            0x3C,
        ];
        let (cpu, cyc, _) = run_ed(&setup, &[0xED, sub]);
        let st = cpu.get_state();
        assert_eq!(
            (st.a, st.b, st.c, st.d, st.e, st.h, st.l),
            (0x3C, 0x11, 0x22, 0x33, 0x44, 0x5A, 0xA5),
            "ED {sub:02X} must leave every register untouched"
        );
        assert_eq!(cyc, 8, "ED {sub:02X} no-ops in 8 T-states");
    }
}
