//! M3a-2j — restore the documented BC=0 repeat count (65536 iterations).
//!
//! The documented Z80 behaviour for LDIR/LDDR with BC=0 is 65536 iterations:
//! the repeat runs until BC wraps back to 0, so BC=0 sweeps the whole 64K.
//! M3a-2i (e0207b4) changed the count to BC (=0 iterations) as the "fix" for
//! the z80doc 089 freeze. The M3a-2j audit of the fixture's ACTUAL runner
//! (wiki/Z80doc Stall) proved the count is NOT 089's residual cause:
//!
//! - 087/088 pass under either count — their DE=HL makes the 65536 sweep a
//!   no-op (self-copy), so they complete and match their doc CRCs (anchored).
//! - 089's schedule deterministically self-destructs at its first BC>=8 pass
//!   (index 544, BC=9..32769): the LDIR writes `.continue` (0x8333) <-
//!   `c0 03 c3 33 83` (data.sp high + the .jump stub at 0x8810), and with
//!   Z=1 (F_in=0xff is preserved by the repeat) that is an unescapable
//!   RET-NZ/INC-BC/JP-0x8333 livelock on ANY faithful machine. The BC=4/5
//!   passes DO escape (the sweep leaves `0e 88` = LD C,0x88 / `31 0c 88` =
//!   LD SP,0x880C of the original `ed 73 0e 88`, so the capture still runs —
//!   the real machine's BC=0x0088 captures), but BC>=8 overwrites 0x8335 with
//!   `c3` and dies. No faithful run completes 089; the stored ef3c3c61 is
//!   unreachable by the 1.2a binary. The count is a faithfulness gap, not the
//!   cause.
//!
//! This file restores the faithful baseline: LDIR/LDDR BC=0 rotates the whole
//! memory (65536 iterations). RED on HEAD (0 iterations moved nothing).
//!
//! Runner note: a 65536-iteration sweep rewrites the ENTIRE memory, including
//! the code after the repeat, so these tests step exactly up to the repeat and
//! one step past it — they never execute the swept-over garbage.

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
    // As in z80_blockmove::run_sweep: the sweep's DE path crosses the
    // ED byte, and hardware re-fetches the prefix/sub-opcode each
    // iteration — the full 65536 sweep completes only when the bytes
    // written over the opcode are ED/<ed> again, so poke those two
    // source bytes (ed_addr is formulaic: 2 survival pokes are added).
    let ed_addr = 0x0100 + 3 + 6 * (pokes.len() + 2) as u16 + 9;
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
    let mut code = vec![0x31, 0x00, 0xFF];
    for &(a, v) in &all {
        code.extend_from_slice(&poke(a, v));
    }
    code.extend_from_slice(&lxi(2, SRC));
    code.extend_from_slice(&lxi(1, DST));
    code.extend_from_slice(&lxi(0, 0));
    debug_assert_eq!(0x0100 + code.len() as u16, ed_addr);
    code.extend_from_slice(&[0xED, ed]);
    (code, ed_addr)
}

/// Run the setup up to (and including) the repeat, then stop — the sweep
/// corrupts everything after it, so the garbage is never executed. The
/// code's own `LXI SP,0FF00h` sets the stack (no field writes needed).
fn run(ed: u8, pokes: &[(u16, u8)]) -> (Cpu, CpmBus) {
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
    cpu.step(&mut bus); // the repeat: 65536 iterations internally on BC=0
    (cpu, bus)
}

/// LDIR BC=0 iterates 65536 times: the whole memory rotates by SRC-DST=0x4DC.
/// Iteration 0 writes mem[DST] <- mem[SRC]; iteration 0x4000 writes
/// mem[DST+0x4000] <- mem[SRC+0x4000]. HL/DE/BC all wrap back, which pins
/// the count to a multiple of 65536; the iteration-0 byte (a k=2 double
/// rotation would read mem[SRC+0x4DC], unpoked, instead) pins k=1 — so the
/// count is exactly 65536. P/V = 0 (BC == 0). RED on HEAD (the 0-iteration
/// count moves nothing, so mem[DST] stays 0).
///
/// Source-integrity note: an upward rotation reads each source byte at
/// iteration i and overwrites it at iteration i+0x4DC, so iterations
/// below 65536-0x4DC read intact sources; the observed iterations (0 and
/// 0x4000) are inside the safe window.
#[test]
fn ldir_bc0_rotates_65536() {
    let pokes = [(SRC, 0x5A), (SRC + 0x4000, 0xC3)];
    let (cpu, mut bus) = run(0xB0, &pokes);
    assert_eq!(
        bus.read(DST),
        0x5A,
        "LDIR BC=0 iter 0: mem[DST] <- mem[SRC] (65536-count, red on 0-count)"
    );
    assert_eq!(
        bus.read(DST + 0x4000),
        0xC3,
        "LDIR BC=0 mid-sweep (iter 0x4000) moved the byte — count > 0x4000"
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

/// LDDR BC=0 iterates 65536 times (downward): mem[DST] <- mem[SRC] at
/// iteration 0, mem[DST-0x200] <- mem[SRC-0x200] at iteration 0x200 (the
/// downward rotation's safe window is the first 0x4DC iterations — after
/// that, sources are overwritten before being read). Registers wrap and
/// the iteration-0 byte pins k=1, so the count is exactly 65536. P/V = 0.
/// RED on HEAD.
#[test]
fn lddr_bc0_rotates_65536() {
    let pokes = [(SRC, 0x5A), (SRC.wrapping_sub(0x200), 0xA5)];
    let (cpu, mut bus) = run(0xB8, &pokes);
    assert_eq!(
        bus.read(DST),
        0x5A,
        "LDDR BC=0 iter 0: mem[DST] <- mem[SRC] (red on 0-count)"
    );
    assert_eq!(
        bus.read(DST.wrapping_sub(0x200)),
        0xA5,
        "LDDR BC=0 (iter 0x200) moved the byte — count > 0x200"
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
