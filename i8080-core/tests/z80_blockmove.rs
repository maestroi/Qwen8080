//! M3a-2i/2j + (suite ed b0) — the block-move repeat rule.
//!
//! History: M3a-2i (e0207b4) changed LDIR/LDDR BC=0 from the documented
//! 65536 iterations to 0 for the z80doc 089 freeze; M3a-2j restored 65536
//! (the M3a-2j audit showed the count was NOT 089's cause — its schedule
//! self-destructs at its first BC>=8 pass on any faithful machine, wiki/
//! Z80doc Stall).
//!
//! The (suite ed b0) item supersedes both: the reference suite's rule for
//! the repeats (ED B0/B8 corpora, 2000 cases, 0 violations under it; see
//! wiki/Sst Adapter and tests/sst_ed_b0.rs) is ONE pass per execution —
//! while the repeat continues (BC != 0 after the decrement) PC stays on
//! the ED prefix and X/Y = bits 11/13 of the PC, so a running program
//! re-fetches the prefix and the block completes across fetches with the
//! hardware's final state (multi-fetch equivalence); a single step past
//! the prefix shows exactly one pass. LDI/LDD always move one byte
//! (BC = 0 wraps to 0xFFFF) and keep the hardware X/Y (bits 3/1 of
//! A + byte) — the ED A0/A8 corpora pin them.
//!
//! The sweep discriminator (SRC = DST + 0x4DC, test 089's geometry): the
//! first pass writes mem[DST] <- mem[SRC].

use i8080_core::{run_cpm, Bus, CpmBus, Cpu, CpuKind};

/// Source/destination scratch (0x4DC apart, as in test 089).
const DST: u16 = 0x2100;
const SRC: u16 = DST + 0x4DC;
/// S Z H P/V C — bit 1 (N) and X/Y masked out (z80_ed's F_MASK).
const F_MASK: u8 = 0xD5;
/// The flags byte after `PUSH PSW` alone (SP = 0FF00h).
const F1: u16 = 0xFEFE;

fn lxi(rp: u8, v: u16) -> Vec<u8> {
    vec![0x01 + (rp << 4), v as u8, (v >> 8) as u8]
}
/// Put `v` at address `a` (LXI H,a / MVI A,v / MOV M,A — no flag effect).
fn poke(a: u16, v: u8) -> Vec<u8> {
    let mut s = lxi(2, a);
    s.extend_from_slice(&[0x3E, v, 0x77]); // MVI A,v / MOV M,A
    s
}

/// Run `setup` + the ED bytes + `obs` at 0100h on a CpmBus; the program
/// ends in JMP 0000h (run_cpm's halt trap). Returns (cpu, bus).
fn run_cpu(setup: &[u8], ed: &[u8], obs: &[u8]) -> (Cpu, CpmBus) {
    let mut code = vec![0x31, 0x00, 0xFF]; // LXI SP,0FF00h
    code.extend_from_slice(setup);
    code.extend_from_slice(ed);
    code.extend_from_slice(obs);
    code.extend_from_slice(&[0xC3, 0x00, 0x00]); // JMP 0000h: halt
    let mut bus = CpmBus::default();
    bus.load(&code);
    let mut cpu = Cpu::with_kind(CpuKind::Z80);
    run_cpm(&mut cpu, &mut bus);
    assert!(bus.halted, "the case never reached the halt");
    (cpu, bus)
}

fn push_psw() -> Vec<u8> {
    vec![0xF5]
}

/// LDI with BC=0 still moves exactly one byte: (DE)<-(HL), HL/DE step,
/// BC wraps 0 -> 0xFFFF, P/V = 1. Green on the old code too (LDI was
/// never on the repeat branch) — a regression pin.
#[test]
fn ldi_bc0_moves_one_byte() {
    let mut setup = vec![0x3E, 0xFF, 0xC6, 0x01]; // p1: f=0x51 (Z,H,C)
    setup.extend_from_slice(&poke(SRC, 0x5A));
    setup.extend_from_slice(&lxi(2, SRC));
    setup.extend_from_slice(&lxi(1, DST));
    setup.extend_from_slice(&lxi(0, 0));
    let (cpu, mut bus) = run_cpu(&setup, &[0xED, 0xA0], &push_psw());
    assert_eq!(bus.read(DST), 0x5A, "LDI moved the byte");
    assert_eq!(
        ((cpu.h() as u16) << 8) | cpu.l() as u16,
        SRC.wrapping_add(1),
        "LDI HL++"
    );
    assert_eq!(
        ((cpu.d() as u16) << 8) | cpu.e() as u16,
        DST.wrapping_add(1),
        "LDI DE++"
    );
    assert_eq!(
        ((cpu.b() as u16) << 8) | cpu.c() as u16,
        0xFFFF,
        "LDI BC 0 -> 0xFFFF"
    );
    assert_eq!(bus.read(F1) & F_MASK, 0x45, "LDI flags (H=0, P/V=1)");
}

/// Run the setup up to (and including) ONE step past the repeat. The
/// repeat no longer sweeps inside one instruction: a single step is one
/// pass, and while it continues (BC != 0 after the decrement) PC stays on
/// the ED prefix — a running program re-fetches and the sweep completes
/// across fetches (multi-fetch equivalence; the first pass still writes
/// mem[DST] <- mem[SRC]).
fn run_one_pass(ed: u8, pokes: &[(u16, u8)]) -> (Cpu, CpmBus, u16) {
    let mut code = vec![0x31, 0x00, 0xFF]; // LXI SP,0FF00h
    code.extend_from_slice(&[0x3E, 0xFF, 0xC6, 0x01]); // p1: f=0x51 (Z,H,C)
    for &(a, v) in pokes {
        code.extend_from_slice(&poke(a, v));
    }
    code.extend_from_slice(&lxi(2, SRC));
    code.extend_from_slice(&lxi(1, DST));
    code.extend_from_slice(&lxi(0, 0));
    let ed_addr = 0x0100 + code.len() as u16;
    code.extend_from_slice(&[0xED, ed]);
    let mut bus = CpmBus::default();
    bus.load(&code);
    let mut cpu = Cpu::with_kind(CpuKind::Z80);
    cpu.set_pc(0x0100);
    let mut n = 0u32;
    while cpu.pc() != ed_addr && n < 4096 {
        cpu.step(&mut bus);
        n += 1;
    }
    assert_eq!(cpu.pc(), ed_addr, "setup never reached the repeat");
    cpu.step(&mut bus); // one pass of the repeat
    (cpu, bus, ed_addr)
}

/// LDIR with BC=0: one pass — mem[DST] <- mem[SRC], HL/DE step +1, BC
/// wraps 0 -> 0xFFFF (the repeat continues), P/V = 1, PC stays on the ED
/// prefix, X/Y = bits 11/13 of the prefix (0 here). f: H=0, N=0, Z/C
/// kept from 0x51.
#[test]
fn ldir_bc0_moves_one_byte_and_freezes_pc() {
    let (cpu, mut bus, ed_addr) = run_one_pass(0xB0, &[(SRC, 0x5A)]);
    assert_eq!(
        bus.read(DST),
        0x5A,
        "LDIR BC=0 pass 0: mem[DST] <- mem[SRC]"
    );
    assert_eq!(
        ((cpu.h() as u16) << 8) | cpu.l() as u16,
        SRC.wrapping_add(1),
        "HL stepped +1 (one pass)"
    );
    assert_eq!(
        ((cpu.d() as u16) << 8) | cpu.e() as u16,
        DST.wrapping_add(1),
        "DE stepped +1"
    );
    assert_eq!(
        ((cpu.b() as u16) << 8) | cpu.c() as u16,
        0xFFFF,
        "BC 0 -> 0xFFFF (the repeat continues)"
    );
    assert_eq!(cpu.pc(), ed_addr, "PC stays on the ED prefix");
    assert_eq!(cpu.get_state().f, 0x45, "Z,C kept; H=N=0; P/V=1; X=Y=0");
}

/// LDDR with BC=0: one pass downward — mem[DST] <- mem[SRC], HL/DE step
/// -1, BC wraps to 0xFFFF, P/V = 1, PC frozen on the prefix.
#[test]
fn lddr_bc0_moves_one_byte_downward() {
    let (cpu, mut bus, ed_addr) = run_one_pass(0xB8, &[(SRC, 0x5A)]);
    assert_eq!(
        bus.read(DST),
        0x5A,
        "LDDR BC=0 pass 0: mem[DST] <- mem[SRC]"
    );
    assert_eq!(
        ((cpu.h() as u16) << 8) | cpu.l() as u16,
        SRC.wrapping_sub(1),
        "HL stepped -1 (one pass)"
    );
    assert_eq!(
        ((cpu.d() as u16) << 8) | cpu.e() as u16,
        DST.wrapping_sub(1),
        "DE stepped -1"
    );
    assert_eq!(
        ((cpu.b() as u16) << 8) | cpu.c() as u16,
        0xFFFF,
        "BC 0 -> 0xFFFF (the repeat continues)"
    );
    assert_eq!(cpu.pc(), ed_addr, "PC stays on the ED prefix");
    assert_eq!(cpu.get_state().f, 0x45, "Z,C kept; H=N=0; P/V=1; X=Y=0");
}
