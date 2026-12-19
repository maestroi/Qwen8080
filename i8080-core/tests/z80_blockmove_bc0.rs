//! M3a-2j + (suite ed b0) — the BC=0 repeat rule.
//!
//! History: the documented Z80 behaviour for LDIR/LDDR with BC=0 is 65536
//! iterations (the repeat runs until BC wraps to 0, sweeping the whole
//! 64K). M3a-2i (e0207b4) changed the count to 0 for the z80doc 089
//! freeze; M3a-2j restored 65536 after auditing the fixture's runner and
//! proving the count was NOT 089's cause (089's schedule self-destructs
//! at its first BC>=8 pass on any faithful machine — wiki/Z80doc Stall).
//!
//! The (suite ed b0) item supersedes both: the reference suite's rule
//! (ED B0/B8 corpora, 2000 cases, 0 violations under it; see wiki/Sst
//! Adapter and tests/sst_ed_b0.rs) is ONE pass per execution — while the
//! repeat continues (BC != 0 after the decrement) PC stays on the ED
//! prefix, so a running program re-fetches the prefix and BC=0 sweeps
//! across 65536 fetches (multi-fetch equivalence) — EXCEPT that the sweep
//! overwrites the instruction's own code bytes around pass ~0xE000 with
//! this geometry, so a BC=0 sweep self-destructs mid-run (the hardware
//! sweep completes inside one instruction; the suite's model re-fetches).
//! A single step past the prefix is therefore exactly one pass, which is
//! what these tests pin.
//!
//! Runner note: the tests step exactly up to the repeat and one step past
//! it — they never execute the swept-over garbage.

use i8080_core::{Bus, CpmBus, Cpu, CpuKind};

/// Destination/source scratch 0x4DC apart (test 089's own geometry).
const DST: u16 = 0x2100;
const SRC: u16 = DST + 0x4DC; // 0x25DC

fn lxi(rp: u8, v: u16) -> Vec<u8> {
    vec![0x01 + (rp << 4), v as u8, (v >> 8) as u8]
}

/// Put `v` at address `a` (LXI H,a / MVI A,v / MOV M,A — no flag effect).
fn poke(a: u16, v: u8) -> Vec<u8> {
    let mut s = lxi(2, a);
    s.extend_from_slice(&[0x3E, v, 0x77]);
    s
}

/// Build: LXI SP,0FF00h; the pokes; LXI H,SRC; LXI D,DST; LXI B,0; ED <ed>.
/// Returns (code, the address of the ED byte).
fn build(ed: u8, pokes: &[(u16, u8)]) -> (Vec<u8>, u16) {
    let mut code = vec![0x31, 0x00, 0xFF];
    for &(a, v) in pokes {
        code.extend_from_slice(&poke(a, v));
    }
    code.extend_from_slice(&lxi(2, SRC));
    code.extend_from_slice(&lxi(1, DST));
    code.extend_from_slice(&lxi(0, 0));
    let ed_addr = 0x0100 + code.len() as u16;
    code.extend_from_slice(&[0xED, ed]);
    (code, ed_addr)
}

/// Run the setup up to (and including) ONE step past the repeat, then
/// stop — one pass of the repeat, PC frozen on the prefix while it
/// continues.
fn run(ed: u8, pokes: &[(u16, u8)]) -> (Cpu, CpmBus, u16) {
    let (code, ed_addr) = build(ed, pokes);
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

/// LDIR BC=0: one pass — mem[DST] <- mem[SRC] (the iteration-0 byte);
/// the second poked byte (SRC+0x4000) stays put (its pass is 0x4000
/// fetches away); HL/DE step +1; BC wraps 0 -> 0xFFFF (the repeat
/// continues); P/V = 1; PC stays on the ED prefix.
#[test]
fn ldir_bc0_moves_one_byte() {
    let pokes = [(SRC, 0x5A), (SRC + 0x4000, 0xC3)];
    let (cpu, mut bus, ed_addr) = run(0xB0, &pokes);
    assert_eq!(
        bus.read(DST),
        0x5A,
        "LDIR BC=0 pass 0: mem[DST] <- mem[SRC]"
    );
    assert_eq!(
        bus.read(DST + 0x4000),
        0x00,
        "the mid-sweep byte is one pass away, not moved"
    );
    assert_eq!(
        ((cpu.h() as u16) << 8) | cpu.l() as u16,
        SRC.wrapping_add(1),
        "HL stepped +1"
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
    assert_ne!(cpu.get_state().f & 0x04, 0, "P/V = 1 (BC != 0)");
}

/// LDDR BC=0: one pass downward — mem[DST] <- mem[SRC]; the second poked
/// byte (SRC-0x200) stays put; HL/DE step -1; BC wraps to 0xFFFF; P/V =
/// 1; PC frozen on the prefix.
#[test]
fn lddr_bc0_moves_one_byte_downward() {
    let pokes = [(SRC, 0x5A), (SRC.wrapping_sub(0x200), 0xA5)];
    let (cpu, mut bus, ed_addr) = run(0xB8, &pokes);
    assert_eq!(
        bus.read(DST),
        0x5A,
        "LDDR BC=0 pass 0: mem[DST] <- mem[SRC]"
    );
    assert_eq!(
        bus.read(DST.wrapping_sub(0x200)),
        0x00,
        "the later-pass byte is not moved"
    );
    assert_eq!(
        ((cpu.h() as u16) << 8) | cpu.l() as u16,
        SRC.wrapping_sub(1),
        "HL stepped -1"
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
    assert_ne!(cpu.get_state().f & 0x04, 0, "P/V = 1 (BC != 0)");
}
