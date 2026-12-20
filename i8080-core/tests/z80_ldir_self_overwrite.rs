//! When DE points at the opcode itself (z80doc test 089 `.ldir_nop`:
//! `de,self+1`, `hl,mem`, BC=0), iteration 0 of LDIR overwrites the B0
//! sub-opcode byte with the source byte. The repeat is suppressed: the
//! core falls through past the sub-opcode byte instead of re-fetching
//! the transformed ED 09 (ADD HL,BC). A core that runs the whole repeat
//! internally with the original sub-opcode instead sweeps 65536
//! iterations and corrupts `.continue` — the z80doc stall; a core that
//! re-fetches at the ED prefix runs the transformed instruction and
//! fails 089's CRC (EF3C3C61, reproduced by tools/z80harness.py only
//! under the fall-through rule; see wiki/Z80doc Stall).
//!
//! The same holds for LDDR->NOP' (090): iteration 0 writes 0x00 over
//! the B8 byte, so the repeat is likewise suppressed.
//!
//! Reference values: idea.asm `.opcode`/`.continue` and tests.asm
//! `.ldir_nop`/`.lddr_nop` (de=self+1, hl=mem, bc=0); z80doc expected
//! CRCs 089 EF3C3C61 / 090 5210121F.

use i8080_core::{Bus, CpmBus, Cpu, CpuKind};

/// Source byte for iteration 0 (test 089's data[12] = 0x09).
const SRC: u16 = 0x25DC;
const SRC_BYTE: u8 = 0x09;

fn lxi(rp: u8, v: u16) -> Vec<u8> {
    vec![0x01 + (rp << 4), v as u8, (v >> 8) as u8]
}

/// Put `v` at address `a` (LXI H,a / MVI A,v / MOV M,A — no flag effect).
fn poke(a: u16, v: u8) -> Vec<u8> {
    let mut s = lxi(2, a);
    s.extend_from_slice(&[0x3E, v, 0x77]);
    s
}

/// Build: LXI SP,0FF00h; poke SRC; LXI H,SRC; LXI D,ed+1; LXI B,0;
/// ED <ed>; NOP NOP. Returns (code, address of the ED byte).
fn build(ed: u8) -> (Vec<u8>, u16) {
    let mut code = vec![0x31, 0x00, 0xFF];
    code.extend_from_slice(&poke(SRC, SRC_BYTE));
    code.extend_from_slice(&lxi(2, SRC));
    // DE is patched below once the ED address is known.
    let de_pos = code.len();
    code.extend_from_slice(&lxi(1, 0));
    code.extend_from_slice(&lxi(0, 0));
    let ed_addr = 0x0100 + code.len() as u16;
    code[de_pos + 1] = (ed_addr + 1) as u8;
    code[de_pos + 2] = ((ed_addr + 1) >> 8) as u8;
    code.extend_from_slice(&[0xED, ed, 0x00, 0x00]);
    (code, ed_addr)
}

fn run_to_ed(ed: u8) -> (Cpu, CpmBus, u16) {
    let (code, ed_addr) = build(ed);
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
    (cpu, bus, ed_addr)
}

fn bc(cpu: &Cpu) -> u16 {
    ((cpu.b() as u16) << 8) | cpu.c() as u16
}
fn de(cpu: &Cpu) -> u16 {
    ((cpu.d() as u16) << 8) | cpu.e() as u16
}
fn hl(cpu: &Cpu) -> u16 {
    ((cpu.h() as u16) << 8) | cpu.l() as u16
}

/// LDIR BC=0 with DE = sub-opcode address: one copy, then the repeat
/// is suppressed and PC falls through past the sub-opcode byte. RED
/// on the internal-loop core (it sweeps 65536 iterations, BC wraps
/// to 0) and on a re-fetch core (next step runs ED 09, moving HL).
#[test]
fn ldir_self_overwrite_suppresses_repeat() {
    let (mut cpu, mut bus, ed_addr) = run_to_ed(0xB0);
    cpu.step(&mut bus); // the LDIR: iteration 0 only
    assert_eq!(
        bus.read(ed_addr + 1),
        SRC_BYTE,
        "iteration 0 wrote the source byte over the B0 sub-opcode"
    );
    assert_eq!(bc(&cpu), 0xFFFF, "BC decremented once, not 65536 times");
    assert_eq!(hl(&cpu), SRC.wrapping_add(1), "HL stepped once");
    assert_eq!(de(&cpu), ed_addr + 2, "DE stepped once");
    assert_eq!(
        cpu.pc(),
        ed_addr + 2,
        "repeat suppressed: PC falls through past the sub-opcode byte"
    );
    cpu.step(&mut bus); // the trailing 0x00 operand byte: NOP
    assert_eq!(hl(&cpu), SRC.wrapping_add(1), "no transformed ED 09 runs");
    assert_eq!(cpu.pc(), ed_addr + 3);
}

/// LDDR BC=0 with DE = sub-opcode address: one copy writes SRC's
/// 0x09 over the B8 byte (z80doc 090's source byte is 0x00, so its
/// suppressed repeat likewise falls through). The essential property
/// is the same: one copy, PC past the sub-opcode byte.
#[test]
fn lddr_self_overwrite_suppresses_repeat() {
    let (mut cpu, mut bus, ed_addr) = run_to_ed(0xB8);
    cpu.step(&mut bus); // the LDDR: iteration 0 only
    assert_eq!(bus.read(ed_addr + 1), SRC_BYTE);
    assert_eq!(bc(&cpu), 0xFFFF);
    assert_eq!(hl(&cpu), SRC.wrapping_sub(1), "HL stepped down once");
    assert_eq!(de(&cpu), ed_addr, "DE stepped down once");
    assert_eq!(
        cpu.pc(),
        ed_addr + 2,
        "repeat suppressed: PC falls through past the sub-opcode byte"
    );
}
