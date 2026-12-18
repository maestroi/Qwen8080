//! M3a-2i — the block-move BC=0 count fix (the z80doc freeze's cause).
//!
//! The core's LDI/LDD/LDIR/LDDR arm ran 65536 copies when BC = 0 on a
//! repeat ("as on hardware") — that claim is wrong and it froze the
//! z80doc tape at test 089 (.ldir_nop: LDIR with BC=0, DE=self+1,
//! HL=mem): the whole-memory sweep rotated every address, corrupting the
//! harness's `.continue` at 0x8333 into `c0 03 c3 33 83` (RET NZ / INC
//! BC / JP 0x8333), which self-destructs for either flag value (NOTES
//! 2026-12-18 handoffs; wiki/Z80doc Stall). Real behaviour: LDI/LDD
//! always move exactly one byte (BC=0 wraps to 0xFFFF); LDIR/LDDR
//! iterate BC times, so BC=0 iterates zero times and moves nothing
//! (z80doc test 089 is the ground-truth case: with the fix 085-088 pass
//! and 089's stall is gone).
//!
//! The sweep discriminator: with SRC = DST + 0x4DC (test 089's own
//! geometry), the old 65536-copy loop writes mem[DST] <- mem[SRC] on
//! its first iteration, so "DST untouched" is red on the old code and
//! green on the fix.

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
/// never on the 65536 branch) — a regression pin.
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

/// LDIR with BC=0 iterates zero times: nothing moves, no register
/// changes, P/V = 0. RED on the old code — its 65536-copy sweep writes
/// mem[DST] <- mem[DST+0x4DC] = the SRC sentinel on the first pass.
#[test]
fn ldir_bc0_transfers_nothing() {
    let mut setup = vec![0x3E, 0xFF, 0xC6, 0x01]; // p1: f=0x51 (Z,H,C)
    setup.extend_from_slice(&poke(SRC, 0x5A));
    setup.extend_from_slice(&lxi(2, SRC));
    setup.extend_from_slice(&lxi(1, DST));
    setup.extend_from_slice(&lxi(0, 0));
    let (cpu, mut bus) = run_cpu(&setup, &[0xED, 0xB0], &push_psw());
    assert_eq!(bus.read(DST), 0x00, "LDIR BC=0 moved nothing");
    assert_eq!(bus.read(SRC), 0x5A, "the source byte is intact");
    assert_eq!(
        ((cpu.h() as u16) << 8) | cpu.l() as u16,
        SRC,
        "HL unchanged"
    );
    assert_eq!(
        ((cpu.d() as u16) << 8) | cpu.e() as u16,
        DST,
        "DE unchanged"
    );
    assert_eq!(((cpu.b() as u16) << 8) | cpu.c() as u16, 0, "BC stays 0");
    assert_eq!(bus.read(F1) & F_MASK, 0x41, "LDIR flags (P/V=0)");
}

/// LDDR with BC=0 iterates zero times: nothing moves, no register
/// changes, P/V = 0. RED on the old code for the same sweep reason.
#[test]
fn lddr_bc0_transfers_nothing() {
    let mut setup = vec![0x3E, 0xFF, 0xC6, 0x01]; // p1: f=0x51 (Z,H,C)
    setup.extend_from_slice(&poke(SRC, 0x5A));
    setup.extend_from_slice(&lxi(2, SRC));
    setup.extend_from_slice(&lxi(1, DST));
    setup.extend_from_slice(&lxi(0, 0));
    let (cpu, mut bus) = run_cpu(&setup, &[0xED, 0xB8], &push_psw());
    assert_eq!(bus.read(DST), 0x00, "LDDR BC=0 moved nothing");
    assert_eq!(bus.read(SRC), 0x5A, "the source byte is intact");
    assert_eq!(
        ((cpu.h() as u16) << 8) | cpu.l() as u16,
        SRC,
        "HL unchanged"
    );
    assert_eq!(
        ((cpu.d() as u16) << 8) | cpu.e() as u16,
        DST,
        "DE unchanged"
    );
    assert_eq!(((cpu.b() as u16) << 8) | cpu.c() as u16, 0, "BC stays 0");
    assert_eq!(bus.read(F1) & F_MASK, 0x41, "LDDR flags (P/V=0)");
}
