//! M3a-2i/2j — the block-move BC=0 count.
//!
//! M3a-2i (e0207b4) changed LDIR/LDDR BC=0 from the documented 65536
//! iterations to 0, believing the 65536 sweep corrupted the z80doc
//! harness's `.continue` at 0x8333 and froze test 089 (.ldir_nop: LDIR
//! with BC=0, DE=self+1, HL=mem). The M3a-2j audit of the fixture's
//! ACTUAL runner (wiki/Z80doc Stall) proved the count is NOT the cause:
//! 089's schedule self-destructs at its first BC>=8 pass on ANY faithful
//! machine (the sweep writes `.continue` <- `c0 03 c3 33 83`, an
//! unescapable RET-NZ/INC-BC/JP livelock; the BC=4/5 passes escape via
//! the `0e 88`/`31 0c 88` leftovers, the real machine's BC=0x0088
//! captures). The count is a faithfulness gap, not the freeze's cause.
//!
//! So M3a-2j restored the documented count (BC=0 -> 65536, lib.rs's
//! block-move arm; the sweep rotates every address, so 087/088 pass
//! under it — their DE=HL makes the sweep a no-op) and pins it here:
//! LDI/LDD always move exactly one byte (BC=0 wraps to 0xFFFF);
//! LDIR/LDDR BC=0 sweeps the whole 64K. The full-count discriminators
//! (mid-sweep + last-iteration bytes) live in tests/z80_blockmove_bc0.rs.
//!
//! The sweep discriminator: with SRC = DST + 0x4DC (test 089's own
//! geometry), the 65536-copy loop writes mem[DST] <- mem[SRC] on its
//! first iteration.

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

/// LDIR with BC=0 iterates 65536 times (the documented count, restored
/// by M3a-2j): the whole memory rotates by SRC-DST. Iteration 0 writes
/// mem[DST] <- mem[SRC]; HL/DE/BC all wrap back; P/V = 0. The sweep
/// overwrites the observation code (and the JMP 0000h terminator), so
/// the run stops one step past the repeat — the sled to 0000h would
/// pass 0005h and trip run_cpm's BDOS trap (which rewrites DE), so the
/// manual stepper is the only clean observation point.
fn run_sweep(ed: u8, pokes: &[(u16, u8)]) -> (Cpu, CpmBus) {
    // The sweep's DE path crosses the ED byte itself: hardware
    // re-fetches the prefix/sub-opcode on every iteration, so a full
    // 65536 sweep completes only if the bytes written over the opcode
    // are ED/<ed> again. Pin that surviving-opcode case by poking the
    // two source bytes that land on the opcode addresses.
    let ed_addr = 0x0100 + 7 + 6 * (pokes.len() + 2) as u16 + 9;
    let mut all: Vec<(u16, u8)> = pokes.to_vec();
    if ed == 0xB0 {
        let i = ed_addr.wrapping_sub(DST);
        all.push((SRC.wrapping_add(i), 0xED));
        all.push((SRC.wrapping_add(i.wrapping_add(1)), 0xB0));
    } else {
        // LDDR writes each address 0x4DC iterations before it is read,
        // so the byte read at iteration i is the original at
        // SRC - (i mod (SRC-DST)): poke the periodic representative.
        let period = SRC.wrapping_sub(DST);
        let rep = |i: u16| SRC.wrapping_sub(i % period);
        let i = DST.wrapping_sub(ed_addr.wrapping_add(1));
        all.push((rep(i), 0xB8));
        all.push((rep(i.wrapping_add(1)), 0xED));
    }
    let mut code = vec![0x31, 0x00, 0xFF]; // LXI SP,0FF00h
    code.extend_from_slice(&[0x3E, 0xFF, 0xC6, 0x01]); // p1: f=0x51 (Z,H,C)
    for &(a, v) in &all {
        code.extend_from_slice(&poke(a, v));
    }
    code.extend_from_slice(&lxi(2, SRC));
    code.extend_from_slice(&lxi(1, DST));
    code.extend_from_slice(&lxi(0, 0));
    debug_assert_eq!(0x0100 + code.len() as u16, ed_addr);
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
    cpu.step(&mut bus); // the repeat: 65536 iterations internally on BC=0
    (cpu, bus)
}

#[test]
fn ldir_bc0_sweeps_65536() {
    let (cpu, mut bus) = run_sweep(0xB0, &[(SRC, 0x5A)]);
    assert_eq!(
        bus.read(DST),
        0x5A,
        "LDIR BC=0 iter 0: mem[DST] <- mem[SRC]"
    );
    assert_eq!(
        ((cpu.h() as u16) << 8) | cpu.l() as u16,
        SRC,
        "HL wrapped back to SRC"
    );
    assert_eq!(
        ((cpu.d() as u16) << 8) | cpu.e() as u16,
        DST,
        "DE wrapped back to DST"
    );
    assert_eq!(
        ((cpu.b() as u16) << 8) | cpu.c() as u16,
        0,
        "BC wrapped to 0"
    );
    assert_eq!(cpu.get_state().f & 0x04, 0, "P/V = 0 (BC == 0)");
}

/// LDDR with BC=0 iterates 65536 times downward: mem[DST] <- mem[SRC]
/// on iteration 0 (HL/DE step -1), registers wrap, P/V = 0.
#[test]
fn lddr_bc0_sweeps_65536() {
    let (cpu, mut bus) = run_sweep(0xB8, &[(SRC, 0x5A)]);
    assert_eq!(
        bus.read(DST),
        0x5A,
        "LDDR BC=0 iter 0: mem[DST] <- mem[SRC]"
    );
    assert_eq!(
        ((cpu.h() as u16) << 8) | cpu.l() as u16,
        SRC,
        "HL wrapped back to SRC"
    );
    assert_eq!(
        ((cpu.d() as u16) << 8) | cpu.e() as u16,
        DST,
        "DE wrapped back to DST"
    );
    assert_eq!(
        ((cpu.b() as u16) << 8) | cpu.c() as u16,
        0,
        "BC wrapped to 0"
    );
    assert_eq!(cpu.get_state().f & 0x04, 0, "P/V = 0 (BC == 0)");
}
