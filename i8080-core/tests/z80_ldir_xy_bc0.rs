//! LDIR/LDDR X/Y flags when the repeat is truncated by a
//! self-overwrite (z80full tests 089/090 `.ldir_nop`/`.lddr_nop`:
//! DE = sub-opcode address, so iteration 0 writes the source byte
//! over the B0/B8 byte and the loop stops with BC != 0).
//!
//! Hardware (the stored `all` CRCs 089 CC93B5EC / 090 CD491C09,
//! reproduced by tools/z80full_model.py variant `ldir_bc0`, and
//! 087/088 unchanged): the repeat's X/Y = bits 3/1 of n = A + the
//! last byte moved are latched only when the loop ends with
//! BC == 0. A self-overwrite truncation leaves X and Y clear.
//! Single-pass LDI/LDD are unaffected (their BC need not reach 0).
//!
//! Setup mirrors z80_ldir_self_overwrite.rs: LXI SP; poke SRC with
//! 0x09; LXI H,SRC; LXI D,ed+1; LXI B,bc; ED <ed>; NOP NOP.

use i8080_core::{CpmBus, Cpu, CpuKind};

const SRC: u16 = 0x25DC;
const SRC_BYTE: u8 = 0x09;
const A_VAL: u8 = 0xA2; // n = A + SRC_BYTE = 0xAB: bit3 = 1, bit1 = 1

fn lxi(rp: u8, v: u16) -> Vec<u8> {
    vec![0x01 + (rp << 4), v as u8, (v >> 8) as u8]
}

fn poke(a: u16, v: u8) -> Vec<u8> {
    let mut s = lxi(2, a);
    s.extend_from_slice(&[0x3E, v, 0x77]);
    s
}

/// Build: LXI SP,0FF00h; MVI A,A_VAL; poke SRC; LXI H,SRC;
/// LXI D,ed+1; LXI B,bc; ED <ed>; NOP NOP.
/// Returns (code, address of the ED byte).
fn build(ed: u8, bc: u16) -> (Vec<u8>, u16) {
    let mut code = vec![0x31, 0x00, 0xFF];
    code.extend_from_slice(&poke(SRC, SRC_BYTE));
    code.extend_from_slice(&[0x3E, A_VAL]); // MVI A, A_VAL (poke clobbered A)
    code.extend_from_slice(&lxi(2, SRC));
    let de_pos = code.len();
    code.extend_from_slice(&lxi(1, 0));
    code.extend_from_slice(&lxi(0, bc));
    let ed_addr = 0x0100 + code.len() as u16;
    code[de_pos + 1] = (ed_addr + 1) as u8;
    code[de_pos + 2] = ((ed_addr + 1) >> 8) as u8;
    code.extend_from_slice(&[0xED, ed, 0x00, 0x00]);
    (code, ed_addr)
}

fn run_to_ed(ed: u8, bc: u16) -> (Cpu, CpmBus, u16) {
    let (code, ed_addr) = build(ed, bc);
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

/// LDIR BC=2, DE = sub-opcode: one copy, BC -> 1 (not 0), so X/Y
/// are clear even though n = 0xAB has bits 3 and 1 set.
#[test]
fn ldir_self_overwrite_truncation_clears_xy() {
    let (mut cpu, mut bus, _ed) = run_to_ed(0xB0, 0x0002);
    cpu.step(&mut bus);
    let f = cpu.get_state().f;
    assert_eq!(
        ((cpu.b() as u16) << 8) | cpu.c() as u16,
        0x0001,
        "BC decremented once"
    );
    assert_eq!(f & 0x08, 0, "X (F bit 3) clear on overwrite truncation");
    assert_eq!(f & 0x20, 0, "Y (F bit 5) clear on overwrite truncation");
}

/// LDIR BC=1, DE = sub-opcode: one copy, BC -> 0, so X/Y latch
/// from n = 0xAB (bit 3 = 1, bit 1 = 1).
#[test]
fn ldir_bc_to_zero_latches_xy_from_n() {
    let (mut cpu, mut bus, _ed) = run_to_ed(0xB0, 0x0001);
    cpu.step(&mut bus);
    let f = cpu.get_state().f;
    assert_eq!(
        ((cpu.b() as u16) << 8) | cpu.c() as u16,
        0,
        "BC decremented to 0"
    );
    assert_eq!(f & 0x08, 0x08, "X = bit 3 of n");
    assert_eq!(f & 0x20, 0x20, "Y = bit 1 of n");
}

/// LDDR BC=2, DE = sub-opcode: one copy down, BC -> 1, X/Y clear.
#[test]
fn lddr_self_overwrite_truncation_clears_xy() {
    let (mut cpu, mut bus, _ed) = run_to_ed(0xB8, 0x0002);
    cpu.step(&mut bus);
    let f = cpu.get_state().f;
    assert_eq!(
        ((cpu.b() as u16) << 8) | cpu.c() as u16,
        0x0001,
        "BC decremented once"
    );
    assert_eq!(f & 0x08, 0, "X (F bit 3) clear on overwrite truncation");
    assert_eq!(f & 0x20, 0, "Y (F bit 5) clear on overwrite truncation");
}

/// LDI (single pass) with BC=2: BC does not reach 0, but LDI is
/// not a repeat — X/Y still latch from n.
#[test]
fn ldi_single_pass_latches_xy_from_n() {
    let (mut cpu, mut bus, _ed) = run_to_ed(0xA0, 0x0002);
    cpu.step(&mut bus);
    let f = cpu.get_state().f;
    assert_eq!(
        ((cpu.b() as u16) << 8) | cpu.c() as u16,
        0x0001,
        "BC decremented once"
    );
    assert_eq!(f & 0x08, 0x08, "X = bit 3 of n");
    assert_eq!(f & 0x20, 0x20, "Y = bit 1 of n");
}
