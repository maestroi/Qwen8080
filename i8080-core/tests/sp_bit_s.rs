//! M3a-2c-r2e — CB BIT's S flag on b<7: every form resets S to 0, plain
//! CB included. The tape's 070-072 (BIT N,A / BIT N,(HL) / BIT N,[R,(HL)])
//! failed their CRCs while the core kept S for plain CB BIT b<7 (the old
//! "plain CB keeps S, DD/FD CB resets" split); the SingleStepTests cb 40/46
//! goldens agree with the tape: every b<7 case wants S=0, whatever the
//! operand's bit 7 or the entering S. BIT 7 keeps taking S from bit 7 (the
//! cb 78 golden passes 1000/1000), and the DD CB form already reset S —
//! both are regression guards here.

use i8080_core::{run_cpm, Bus, CpmBus, Cpu, CpuKind};

/// (HL)/IX scratch byte.
const DATA: u16 = 0x2000;
/// S Z H P/V C — bit 1 (N) and the undocumented X/Y (3,5) are masked out
/// (z80-cb's F_MASK; the BIT goldens' X/Y for (HL) fit no rule and z80test
/// masks f5/f3 for the BIT tests).
const F_MASK: u8 = 0xD5;

/// Flag presets (the z80-cb group): P2 = S=1, C=1 (MVI A,0C0h / ADI 0C0h
/// -> A=80h, S=1, C=1); P3 = H=1 only.
fn p2() -> Vec<u8> {
    vec![0x3E, 0xC0, 0xC6, 0xC0]
}
fn p3() -> Vec<u8> {
    vec![0x3E, 0x01, 0xE6, 0x01]
}

/// Put `v` at `a` and leave HL = a (no flag effect: MVI/MOV).
fn poke(a: u16, v: u8) -> Vec<u8> {
    let mut s = vec![0x21, a as u8, (a >> 8) as u8]; // LXI H,a
    s.extend_from_slice(&[0x3E, v, 0x77]); // MVI A,v / MOV M,A
    s
}

/// preset + setup + one CB/DD CB instruction + PUSH PSW; returns the flags
/// byte at 0FEFEh.
fn run_flags(preset: &[u8], setup: &[u8], body: &[u8]) -> u8 {
    let mut code = vec![0x31, 0x00, 0xFF]; // LXI SP,0FF00h
    code.extend_from_slice(preset);
    code.extend_from_slice(setup);
    code.extend_from_slice(body);
    code.push(0xF5); // PUSH PSW: A at 0FEFFh, flags at 0FEFEh
    code.extend_from_slice(&[0x0E, 0x00, 0xCD, 0x05, 0x00]); // MVI C,0 / CALL 5
    let mut bus = CpmBus::default();
    bus.load(&code);
    let mut cpu = Cpu::with_kind(CpuKind::Z80);
    run_cpm(&mut cpu, &mut bus);
    assert!(bus.halted, "the case never reached BDOS fn 0");
    bus.read(0xFEFE)
}

#[test]
fn bit0_b_plain_cb_resets_s() {
    // P2 (S=1, C=1), B=80h, BIT 0,B: bit0=0 -> Z=1, PV=1, H=1, C=1 kept,
    // S=0 (the b<7 reset — the old keep-S rule gave 0xD5 here).
    let setup = vec![0x06, 0x80]; // MVI B,80h
    let f = run_flags(&p2(), &setup, &[0xCB, 0x40]);
    assert_eq!(f & F_MASK, 0x55, "BIT 0,B of 80h: S=0, Z=1, PV=1, H=1, C=1");
}

#[test]
fn bit0_hl_plain_cb_resets_s() {
    // (HL)=80h, BIT 0,(HL): same reset (the tape's 071).
    let setup = poke(DATA, 0x80);
    let f = run_flags(&p2(), &setup, &[0xCB, 0x46]);
    assert_eq!(f & F_MASK, 0x55, "BIT 0,(HL) of 80h: S=0");
}

#[test]
fn bit1_hl_zero_bit_resets_s() {
    // (HL)=01h, BIT 1,(HL): bit1=0 -> Z=1, PV=1, H=1, C=1, S=0.
    let setup = poke(DATA, 0x01);
    let f = run_flags(&p2(), &setup, &[0xCB, 0x4E]);
    assert_eq!(f & F_MASK, 0x55, "BIT 1,(HL) of 01h: S=0");
}

#[test]
fn bit7_still_takes_s_from_bit7() {
    // P3 (S=0), B=80h, BIT 7,B -> S=1 (unchanged ruling; cb 78 golden).
    let setup = vec![0x06, 0x80];
    let f = run_flags(&p3(), &setup, &[0xCB, 0x78]);
    assert_eq!(f & F_MASK, 0x90, "BIT 7,B of 80h: S=1, H=1, Z=0, PV=0");
    // P2 (S=1), B=00h, BIT 7,B -> bit7=0 clears S.
    let setup = vec![0x06, 0x00];
    let f = run_flags(&p2(), &setup, &[0xCB, 0x78]);
    assert_eq!(f & F_MASK, 0x55, "BIT 7,B of 00h: S=0, Z=1, PV=1, H=1, C=1");
}

#[test]
fn dd_cb_bit0_hl_resets_s_too() {
    // IX=DATA, (IX+0)=80h, BIT 0,(IX+0): S=0 — the DD CB form already did
    // this; guard while plain CB joins the same ruling.
    let mut setup = vec![0xDD, 0x21, DATA as u8, (DATA >> 8) as u8]; // LD IX,DATA
    setup.extend_from_slice(&poke(DATA, 0x80));
    let f = run_flags(&p2(), &setup, &[0xDD, 0xCB, 0x00, 0x46]);
    assert_eq!(f & F_MASK, 0x55, "BIT 0,(IX+0) of 80h: S=0");
}
