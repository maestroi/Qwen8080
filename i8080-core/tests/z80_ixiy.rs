//! M6 — DD/FD-prefixed instructions with displacements on IX and IY, the
//! relative-jump family (JR/JR Z/NZ/C/NC, DJNZ), EXX, EX AF,AF', the
//! 16-bit PUSH/POP of IX/IY and LD SP,IX/IY.
//!
//! Ground truth: the documented Z80 index-register group (the table every
//! Z80 reference carries — CPCWiki's Z80 page, read as data), whose
//! encodings are cross-checked against ZEXDOC's own tstr lines
//! (.git/openloop-ref/zexdoc.z80: `<0ddh,9>` = ADD IX,BC with field 2 =
//! the index itself per its 'add ix,<bc,de,ix,sp>' message;
//! `<0ddh,086h,1>` = ADD A,(IX+1); `<0ddh,0cbh,1,046h>` = BIT 0,(IX+1);
//! `<0ddh,023h>`/`<0ddh,024h>`/`<0ddh,02ch>` = INC IX / INC IXH / INC
//! IXL with no displacement byte; `<0ddh,034h,1>` = INC (IX+1);
//! `<0ddh,026h>` = LD H,(IX+d)). Displacement is a signed byte after the
//! sub-opcode exactly when the rm field is 6 (mod-rm) or for the CB
//! sub-prefix; INC/DEC of IX/IY/IXH/IXL take none. Flag effects: ALU
//! (ix+d) ops are the 8080 ALU rules (same helper model as the 8080
//! decode); ADD ix,rr keeps S/Z/P with H = bit-11 carry and C = carry
//! out (as ADD HL,rr); INC/DEC ixh/ixl/(ix+d) set S/Z/H(bit-3)/P-V
//! (overflow) with C untouched and N the hardwired bit until M7 (DEC's
//! 1 matches, INC's 0 cannot be expressed — compares mask bit 1 out,
//! F_MASK 0D5h like z80-cb/z80-ed); INC/DEC ix/iy touch no flags.
//! T-cycle values remain placeholders.

use i8080_core::{run_cpm, Bus, CpmBus, Cpu, CpuKind};

/// Scratch byte and the nn operand slot.
const DATA: u16 = 0x2000;
const NN: u16 = 0x3000;
/// The flags byte after `PUSH PSW` alone (SP = 0FF00h).
const F1: u16 = 0xFEFE;
/// The IX low byte after `PUSH PSW` + `PUSH IX` (SP = 0FEFC..0FEFD).
const F2: u16 = 0xFEFC;
/// S Z H P/V C — bit 1 (N) is hardwired 1 until M7; X/Y (bits 3,5) are M7.
const F_MASK: u8 = 0xD5;

/// Run `setup` + `body` at 0100h on a CpmBus; the program ends in
/// JMP 0000h (run_cpm's halt trap — registers stay readable). Returns
/// (cpu, bus) for direct state/memory checks.
fn run_cpu(setup: &[u8], body: &[u8]) -> (Cpu, CpmBus) {
    let mut code = vec![0x31, 0x00, 0xFF]; // LXI SP,0FF00h
    code.extend_from_slice(setup);
    code.extend_from_slice(body);
    code.extend_from_slice(&[0xC3, 0x00, 0x00]); // JMP 0000h: halt
    let mut bus = CpmBus::default();
    bus.load(&code);
    let mut cpu = Cpu::with_kind(CpuKind::Z80);
    run_cpm(&mut cpu, &mut bus);
    assert!(bus.halted, "the case never reached the halt");
    (cpu, bus)
}

fn mvi(r: u8, v: u8) -> Vec<u8> {
    vec![0x06 + r * 8, v]
}
fn lxi(rp: u8, v: u16) -> Vec<u8> {
    vec![0x01 + (rp << 4), v as u8, (v >> 8) as u8]
}
/// Put `v` at address `a` (LXI H,a / MVI A,v / MOV M,A — no flag effect).
fn poke(a: u16, v: u8) -> Vec<u8> {
    let mut s = lxi(2, a);
    s.extend_from_slice(&mvi(7, v));
    s.push(0x77);
    s
}
/// Flag presets — distinctive 8080-documented starting states, re-read
/// post-M7: P1 f=51h (Z,H,C; ADD's P/V is overflow=0, N=0), P2 f=81h (S,C),
/// P3 f=10h (H set — the Z80 AND always sets H — N=0, rest clear).
fn p1() -> Vec<u8> {
    vec![0x3E, 0xFF, 0xC6, 0x01]
}
fn p2() -> Vec<u8> {
    vec![0x3E, 0xC0, 0xC6, 0xC0]
}
fn p3() -> Vec<u8> {
    vec![0x3E, 0x01, 0xE6, 0x01]
}
fn push_psw() -> Vec<u8> {
    vec![0xF5]
}
/// The expected masked flag byte from (S,Z,H,P,V,C).
fn f(s: bool, z: bool, h: bool, p: bool, c: bool) -> u8 {
    u8::from(s) * 0x80 + u8::from(z) * 0x40 + u8::from(h) * 0x10 + u8::from(p) * 0x04 + u8::from(c)
}

/// Case tuples (preset, inputs, opcode, expected result, expected flags).
type AluCase = (Vec<u8>, u8, u8, u8, i8, u8, u8);
type IncdecCase = (Vec<u8>, u16, u8, u16, u8);
type IncmemCase = (Vec<u8>, u16, u8, u8, i8, u8, u8);
type AddixCase = (Vec<u8>, u16, Vec<u8>, u8, u16, u8);

/// LD IX/IY,nn; INC/DEC (no flags); LD (nn),rr little-endian; LD
/// rr,(nn); PUSH rr byte order (high byte first) and SP arithmetic.
#[test]
fn ld_ix_nn_and_nn_ix_round_trip() {
    // IX: LD IX,1234h; INC IX -> 1235; DEC IX -> 1234; LD (NN),IX;
    // LD IX,(NN); PUSH IX.
    let body = [
        0xDD, 0x21, 0x34, 0x12, // LD IX,1234h
        0xDD, 0x23, // INC IX
        0xDD, 0x2B, // DEC IX
        0xDD, 0x22, 0x00, 0x30, // LD (3000h),IX
        0xDD, 0x2A, 0x00, 0x30, // LD IX,(3000h)
        0xDD, 0xE3, // PUSH IX
    ]
    .to_vec();
    let (cpu, mut bus) = run_cpu(&[], &body);
    assert_eq!(bus.read(NN), 0x34, "LD (nn),IX low");
    assert_eq!(bus.read(NN + 1), 0x12, "LD (nn),IX high");
    assert_eq!(bus.read(F1), 0x34, "PUSH IX low byte");
    assert_eq!(bus.read(F1 + 1), 0x12, "PUSH IX high byte");
    assert_eq!(cpu.sp(), F1, "PUSH IX dropped SP by 2");

    // IY: same via FD.
    let body = [
        0xFD, 0x21, 0x34, 0x12, // LD IY,1234h
        0xFD, 0x23, // INC IY
        0xFD, 0x2B, // DEC IY
        0xFD, 0xE3, // PUSH IY
    ]
    .to_vec();
    let (cpu, mut bus) = run_cpu(&[], &body);
    assert_eq!(bus.read(F1), 0x34, "PUSH IY low byte");
    assert_eq!(bus.read(F1 + 1), 0x12, "PUSH IY high byte");
    assert_eq!(cpu.sp(), F1, "PUSH IY dropped SP by 2");
}

/// INC/DEC of IX/IY (16-bit) touch no flags: preset P1, INC+DEC, the
/// flag byte is still P1's and the index round-tripped.
#[test]
fn inc_dec_ix_iy_touch_no_flags() {
    let body = [
        0xDD, 0x21, 0x00, 0x20, // LD IX,2000h
        0xDD, 0x23, // INC IX
        0xDD, 0x2B, // DEC IX
        0xF5, // PUSH PSW
        0xDD, 0xE3, // PUSH IX
    ]
    .to_vec();
    let (_cpu, mut bus) = run_cpu(&p1(), &body);
    assert_eq!(
        bus.read(F1) & F_MASK,
        0x51,
        "P1 flags untouched by INC/DEC IX"
    );
    assert_eq!(bus.read(F2), 0x00, "IX low");
    assert_eq!(bus.read(F2 + 1), 0x20, "IX high");

    let body = [
        0xFD, 0x21, 0x00, 0x20, // LD IY,2000h
        0xFD, 0x23, // INC IY
        0xFD, 0x2B, // DEC IY
        0xF5, // PUSH PSW
        0xFD, 0xE3, // PUSH IY
    ]
    .to_vec();
    let (_cpu, mut bus) = run_cpu(&p1(), &body);
    assert_eq!(
        bus.read(F1) & F_MASK,
        0x51,
        "P1 flags untouched by INC/DEC IY"
    );
    assert_eq!(bus.read(F2), 0x00, "IY low");
    assert_eq!(bus.read(F2 + 1), 0x20, "IY high");
}

/// LD r,(ix+d) for every rm field (B,C,D,E,H,L,A — both the 0x46+ encoding
/// and the 0x26/0x2E H/L forms) and LD (ix+d),r for every source, with a
/// negative displacement too.
#[test]
fn ld_r_ixd_and_ixd_r_all_registers() {
    // LD r,(ix+d): each register gets a distinct byte.
    for (r, op) in [
        (0u8, 0x46u8),
        (1, 0x4E),
        (2, 0x56),
        (3, 0x5E),
        (4, 0x66),
        (5, 0x6E),
        (7, 0x7E),
    ] {
        let val = 0x50 + r;
        let mut setup = poke(DATA + 5, val);
        setup.extend_from_slice(&[0xDD, 0x21, 0x00, 0x20]); // LD IX,DATA
        setup.extend_from_slice(&[0xDD, op, 0x05]); // LD r,(IX+5)
        let (cpu, _bus) = run_cpu(&setup, &[]);
        let got = match r {
            0 => cpu.b(),
            1 => cpu.c(),
            2 => cpu.d(),
            3 => cpu.e(),
            4 => cpu.h(),
            5 => cpu.l(),
            _ => cpu.a(),
        };
        assert_eq!(got, val, "LD {r}-reg,(IX+5)");
    }
    // The 0x26/0x2E forms: LD IXH/IXL,n — immediate stores into the
    // index halves with NO displacement byte (the fixture's hardware;
    // pinned by the ROM's 'ld <ixh,ixl,iyh,iyl>,nn' group).
    let mut setup = poke(DATA, 0x00);
    setup.extend_from_slice(&[0xDD, 0x21, 0x00, 0x20]); // LD IX,DATA
    setup.extend_from_slice(&[0xDD, 0x26, 0xAB]); // LD IXH,ABh
    setup.extend_from_slice(&[0xF5, 0xDD, 0xE3]); // PUSH PSW; PUSH IX
    let (_cpu, mut bus) = run_cpu(&setup, &[]);
    assert_eq!(bus.read(F2), 0x00, "DD 26: IX low kept");
    assert_eq!(bus.read(F2 + 1), 0xAB, "DD 26: IXH = n");
    let mut setup = poke(DATA, 0x00);
    setup.extend_from_slice(&[0xDD, 0x21, 0x00, 0x20]); // LD IX,DATA
    setup.extend_from_slice(&[0xDD, 0x2E, 0xCD]); // LD IXL,CDh
    setup.extend_from_slice(&[0xF5, 0xDD, 0xE3]); // PUSH PSW; PUSH IX
    let (_cpu, mut bus) = run_cpu(&setup, &[]);
    assert_eq!(bus.read(F2), 0xCD, "DD 2E: IXL = n");
    assert_eq!(bus.read(F2 + 1), 0x20, "DD 2E: IX high kept");

    // LD (ix+d),r: each source lands at DATA+5 (r=6 is HALT, not indexed).
    for r in [0u8, 1, 2, 3, 4, 5, 7] {
        let val = 0xC0 + r;
        let mut setup = mvi(r, val);
        setup.extend_from_slice(&[0xDD, 0x21, 0x00, 0x20]); // LD IX,DATA
        setup.extend_from_slice(&[0xDD, 0x70 | r, 0x05]); // LD (IX+5),r
        let (_cpu, mut bus) = run_cpu(&setup, &[]);
        assert_eq!(bus.read(DATA + 5), val, "LD (IX+5),{r}-reg");
    }

    // Negative displacement: IX = DATA+8, (IX-8) = DATA.
    let mut setup = poke(DATA, 0xEF);
    setup.extend_from_slice(&[0xDD, 0x21, 0x08, 0x20]); // LD IX,2008h
    setup.extend_from_slice(&[0xDD, 0x46, 0xF8]); // LD B,(IX-8)
    let (cpu, _) = run_cpu(&setup, &[]);
    assert_eq!(cpu.b(), 0xEF, "LD B,(IX-8) with negative displacement");
}

/// ALU A,(ix+d) for all eight classes — the ALU flag rules on the
/// indexed operand (H = the bit-3 borrow of the subtract, as the
/// fixture's hardware does, pinned by the ROM's alu8x group), including
/// the carry-in of ADC/SBC and a negative displacement.
#[test]
fn alu_a_ixd_all_classes() {
    // (preset, a, mem, opcode, disp, expected A, expected masked flags)
    let cases: [AluCase; 9] = [
        (
            p3(),
            0x10,
            0x20,
            0x86,
            0,
            0x30,
            f(false, false, false, false, false),
        ), // ADD
        (
            p1(),
            0x10,
            0x20,
            0x8E,
            0,
            0x31,
            f(false, false, false, false, false),
        ), // ADC, C-in 1: 31h has 3 bits
        (
            p3(),
            0x10,
            0x20,
            0x96,
            0,
            0xF0,
            f(true, false, false, false, true),
        ), // SUB: 0-0 no bit-3 borrow
        (
            p2(),
            0x10,
            0x20,
            0x9E,
            0,
            0xEF,
            f(true, false, true, false, true),
        ), // SBC, C-in 1: 0 < 0+1 borrows
        (
            p1(),
            0xF0,
            0x33,
            0xA6,
            0,
            0x30,
            f(false, false, true, true, false),
        ), // AND
        (
            p3(),
            0xFF,
            0x0F,
            0xAE,
            0,
            0xF0,
            f(true, false, false, true, false),
        ), // XOR
        (
            p2(),
            0x0F,
            0xF0,
            0xB6,
            0,
            0xFF,
            f(true, false, false, true, false),
        ), // OR
        (
            p3(),
            0x20,
            0x20,
            0xBE,
            0,
            0x20,
            f(false, true, false, false, false),
        ), // CP: equal nibbles, no borrow
        (
            p3(),
            0x80,
            0x80,
            0x86,
            0,
            0x00,
            f(false, true, false, true, true),
        ), // ADD 80+80: carry, Z
    ];
    for (preset, a, mem, op, disp, want_a, want_f) in cases {
        let mut setup = preset;
        setup.extend_from_slice(&poke(DATA, mem));
        setup.extend_from_slice(&mvi(7, a));
        setup.extend_from_slice(&[0xDD, 0x21, 0x00, 0x20]); // LD IX,DATA
        setup.extend_from_slice(&[0xDD, op, disp as u8]);
        setup.extend_from_slice(&push_psw());
        let (cpu, mut bus) = run_cpu(&setup, &[]);
        assert_eq!(cpu.a(), want_a, "ALU {op:02X} (IX{disp:+}) result");
        assert_eq!(
            bus.read(F1) & F_MASK,
            want_f,
            "ALU {op:02X} (IX{disp:+}) flags (got {:02X})",
            bus.read(F1)
        );
    }
}

/// INC/DEC IXH and IXL: the documented S/Z/H(bit-3)/P-V(overflow) flags
/// with C untouched, at the 7F/80/00/FF edges, and the half-byte landing
/// in the right byte of IX.
#[test]
fn inc_dec_ixh_ixl_flags() {
    // (preset, ix, opcode, expected ix after, expected masked flags)
    let cases: [IncdecCase; 4] = [
        (p1(), 0x7F00, 0x24, 0x8000, f(true, false, true, true, true)), // INC IXH 7F->80
        (
            p3(),
            0x8000,
            0x25,
            0x7F00,
            f(false, false, true, true, false),
        ), // DEC IXH 80->7F
        (
            p3(),
            0x00FF,
            0x2C,
            0x0000,
            f(false, true, true, false, false),
        ), // INC IXL FF->00
        (
            p3(),
            0x0000,
            0x2D,
            0x00FF,
            f(true, false, true, false, false),
        ), // DEC IXL 00->FF: no overflow
    ];
    for (preset, ix, op, want_ix, want_f) in cases {
        let mut setup = preset;
        setup.extend_from_slice(&[
            0xDD,
            0x21,
            ix as u8,
            (ix >> 8) as u8, // LD IX,ix
            0xDD,
            op,   // INC/DEC IXH/IXL
            0xF5, // PUSH PSW
            0xDD,
            0xE3, // PUSH IX
        ]);
        let (_cpu, mut bus) = run_cpu(&setup, &[]);
        assert_eq!(
            bus.read(F1) & F_MASK,
            want_f,
            "op {op:02X} on IX={ix:04X}: flags (got {:02X})",
            bus.read(F1)
        );
        assert_eq!(bus.read(F2), want_ix as u8, "op {op:02X}: IX low");
        assert_eq!(
            bus.read(F2 + 1),
            (want_ix >> 8) as u8,
            "op {op:02X}: IX high"
        );
    }
    // The IY mirror of one case: DEC IXL of 80h -> 7Fh (iy = 0080h).
    let setup = p3();
    let (_cpu, mut bus) = run_cpu(
        &setup,
        &[0xFD, 0x21, 0x80, 0x00, 0xFD, 0x2D, 0xF5, 0xFD, 0xE3],
    );
    assert_eq!(
        bus.read(F1) & F_MASK,
        f(false, false, true, true, false),
        "DEC IXL"
    );
    assert_eq!(bus.read(F2), 0x7F, "IY low");
    assert_eq!(bus.read(F2 + 1), 0x00, "IY high");
}

/// INC/DEC (ix+d) with the same flags, at the edges and with a negative
/// displacement.
#[test]
fn inc_dec_ixd_flags() {
    // (preset, ix, mem@DATA, opcode, disp, expected mem, expected flags)
    let cases: [IncmemCase; 4] = [
        (
            p3(),
            DATA,
            0x7F,
            0x34,
            0,
            0x80,
            f(true, false, true, true, false),
        ), // INC 7F->80
        (
            p3(),
            DATA,
            0x80,
            0x35,
            0,
            0x7F,
            f(false, false, true, true, false),
        ), // DEC 80->7F
        (
            p1(),
            DATA,
            0x0F,
            0x34,
            5,
            0x10,
            f(false, false, true, false, true),
        ), // INC 0F->10, C kept
        (
            p3(),
            DATA + 8,
            0x01,
            0x35,
            -7,
            0x00,
            f(false, true, false, false, false),
        ), // DEC (IX-7) 01->00: no borrow
    ];
    for (preset, ix, mem, op, disp, want_mem, want_f) in cases {
        let addr = ix.wrapping_add(disp as i16 as u16);
        let mut setup = preset;
        setup.extend_from_slice(&poke(addr, mem));
        setup.extend_from_slice(&[0xDD, 0x21, ix as u8, (ix >> 8) as u8]);
        setup.extend_from_slice(&[0xDD, op, disp as u8]);
        setup.extend_from_slice(&push_psw());
        let (_cpu, mut bus) = run_cpu(&setup, &[]);
        assert_eq!(bus.read(addr), want_mem, "op {op:02X} (IX{disp:+}) mem");
        assert_eq!(
            bus.read(F1) & F_MASK,
            want_f,
            "op {op:02X} (IX{disp:+}) flags (got {:02X})",
            bus.read(F1)
        );
    }
}

/// ADD ix,rr for all four source fields — field 2 is the index itself
/// (ZEXDOC's 'add ix,<bc,de,ix,sp>'); H = bit-11 carry, C = carry out,
/// S/Z/P untouched.
#[test]
fn add_ix_rr_all_fields() {
    // (preset, ix, setup bytes, opcode, expected ix, expected masked flags)
    let cases: [AddixCase; 4] = [
        (p1(), 0xFFF0, lxi(0, 0x0020), 0x09, 0x0010, 0x51), // +BC: C=1,H=1
        (p2(), 0x2000, lxi(1, 0x0000), 0x19, 0x2000, 0x80), // +DE=0: H=C=0, S kept
        (p3(), 0x2000, vec![], 0x29, 0x4000, 0x00),         // +IX: doubles
        (p3(), 0x0100, vec![], 0x39, 0x0000, 0x11),         // +SP: wraps, C=1,H=1
    ];
    for (preset, ix, extra, op, want_ix, want_f) in cases {
        let mut setup = preset;
        setup.extend_from_slice(&extra);
        setup.extend_from_slice(&[0xDD, 0x21, ix as u8, (ix >> 8) as u8]);
        setup.extend_from_slice(&[0xDD, op, 0xF5, 0xDD, 0xE3]);
        let (_cpu, mut bus) = run_cpu(&setup, &[]);
        assert_eq!(
            bus.read(F1) & F_MASK,
            want_f,
            "ADD IX,{op:02X} flags (got {:02X})",
            bus.read(F1)
        );
        assert_eq!(bus.read(F2), want_ix as u8, "ADD IX result low");
        assert_eq!(bus.read(F2 + 1), (want_ix >> 8) as u8, "ADD IX result high");
    }
}

/// PUSH/POP IX and IY (byte order, SP arithmetic), LD SP,IX/IY, and
/// JP (IX)/(IY) control flow.
#[test]
fn push_pop_ix_iy_ld_sp_jp() {
    // PUSH IX / POP IX round-trip; SP back to 0FF00h; IX still 1234h.
    let body = [
        0xDD, 0x21, 0x34, 0x12, // LD IX,1234h
        0xDD, 0xE3, // PUSH IX
        0xDD, 0xE1, // POP IX
        0xDD, 0x22, 0x00, 0x30, // LD (3000h),IX
    ]
    .to_vec();
    let (cpu, mut bus) = run_cpu(&[], &body);
    assert_eq!(cpu.sp(), 0xFF00, "POP IX restored SP");
    assert_eq!(bus.read(NN), 0x34, "IX low after round-trip");
    assert_eq!(bus.read(NN + 1), 0x12, "IX high after round-trip");

    // Same for IY.
    let body = [
        0xFD, 0x21, 0x34, 0x12, // LD IY,1234h
        0xFD, 0xE3, // PUSH IY
        0xFD, 0xE1, // POP IY
        0xFD, 0x22, 0x00, 0x30, // LD (3000h),IY
    ]
    .to_vec();
    let (cpu, mut bus) = run_cpu(&[], &body);
    assert_eq!(cpu.sp(), 0xFF00, "POP IY restored SP");
    assert_eq!(bus.read(NN), 0x34, "IY low after round-trip");
    assert_eq!(bus.read(NN + 1), 0x12, "IY high after round-trip");

    // LD SP,IX: SP = 1234h, then PUSH B lands at 1232h/1233h.
    let body = [
        0xDD, 0x21, 0x34, 0x12, // LD IX,1234h
        0xDD, 0xF9, // LD SP,IX
        0x06, 0xAB, // MVI B,0ABh
        0x0E, 0xCD, // MVI C,0CDh
        0xC5, // PUSH B
    ]
    .to_vec();
    let (cpu, mut bus) = run_cpu(&[], &body);
    assert_eq!(cpu.sp(), 0x1232, "LD SP,IX then PUSH B dropped SP by 2");
    assert_eq!(bus.read(0x1233), 0xAB, "PUSH B high at SP-1");
    assert_eq!(bus.read(0x1232), 0xCD, "PUSH B low at SP-2");

    // LD SP,IY.
    let body = [0xFD, 0x21, 0x34, 0x12, 0xFD, 0xF9].to_vec();
    let (cpu, _) = run_cpu(&[], &body);
    assert_eq!(cpu.sp(), 0x1234, "LD SP,IY");

    // JP (IX): the body starts at 0103h (after LXI SP), so the target
    // MVI A,77h lands at 010Ch.
    let body = [
        0xDD, 0x21, 0x0C, 0x01, // LD IX,010Ch
        0xDD, 0xE9, // JP (IX)
        0xC3, 0x00, 0x00, // trap (skipped)
        0x3E, 0x77, // target: MVI A,77h
        0xC3, 0x00, 0x00, // JMP 0000h
    ]
    .to_vec();
    let (cpu, _bus) = run_cpu(&[], &body);
    assert_eq!(cpu.a(), 0x77, "JP (IX) reached the target");

    // JP (IY).
    let body = [
        0xFD, 0x21, 0x0C, 0x01, // LD IY,010Ch
        0xFD, 0xE9, // JP (IY)
        0xC3, 0x00, 0x00, // trap (skipped)
        0x3E, 0x77, // target: MVI A,77h
        0xC3, 0x00, 0x00, // JMP 0000h
    ]
    .to_vec();
    let (cpu, _bus) = run_cpu(&[], &body);
    assert_eq!(cpu.a(), 0x77, "JP (IY) reached the target");
}

/// DD CB d op: the CB computation on the (ix+d) byte — RLC, BIT, SET,
/// RES — with the documented flags and a negative displacement.
#[test]
fn dd_cb_ixd_ops() {
    // RLC (IX+0) of 81h -> 03h, C=1, P=1.
    let mut setup = poke(DATA, 0x81);
    setup.extend_from_slice(&p3());
    setup.extend_from_slice(&[0xDD, 0x21, 0x00, 0x20]);
    setup.extend_from_slice(&[0xDD, 0xCB, 0x00, 0x00]); // RLC (IX+0)
    setup.extend_from_slice(&push_psw());
    let (_cpu, mut bus) = run_cpu(&setup, &[]);
    assert_eq!(bus.read(DATA), 0x03, "RLC (IX+0)");
    assert_eq!(
        bus.read(F1) & F_MASK,
        f(false, false, false, true, true),
        "RLC flags"
    );

    // BIT 0,(IX+0) of 81h: Z=P/V=0, H=1, C kept (P2: C=1), and S RESET
    // to 0 — the DD/FD CB BIT quirk (SingleStepTests dd/fd cb 46..7e,
    // 10000 cases; plain CB keeps S, this form does not).
    let mut setup = p2();
    setup.extend_from_slice(&poke(DATA, 0x81));
    setup.extend_from_slice(&[0xDD, 0x21, 0x00, 0x20, 0xDD, 0xCB, 0x00, 0x46]);
    setup.extend_from_slice(&push_psw());
    let (_cpu, mut bus) = run_cpu(&setup, &[]);
    assert_eq!(bus.read(DATA), 0x81, "BIT never writes");
    assert_eq!(
        bus.read(F1) & F_MASK,
        f(false, false, true, false, true),
        "BIT 0 flags"
    );

    // SET 0,(IX+0) of 80h -> 81h, flags untouched (P2).
    let mut setup = p2();
    setup.extend_from_slice(&poke(DATA, 0x80));
    setup.extend_from_slice(&[0xDD, 0x21, 0x00, 0x20, 0xDD, 0xCB, 0x00, 0xC6]);
    setup.extend_from_slice(&push_psw());
    let (_cpu, mut bus) = run_cpu(&setup, &[]);
    assert_eq!(bus.read(DATA), 0x81, "SET 0 (IX+0)");
    assert_eq!(bus.read(F1) & F_MASK, 0x81, "SET leaves flags");

    // RES 1,(IX+0) of FFh -> FDh, flags untouched (P1). RES = 10 bbb rrr:
    // RES 1,(HL) = 8Eh.
    let mut setup = p1();
    setup.extend_from_slice(&poke(DATA, 0xFF));
    setup.extend_from_slice(&[0xDD, 0x21, 0x00, 0x20, 0xDD, 0xCB, 0x00, 0x8E]);
    setup.extend_from_slice(&push_psw());
    let (_cpu, mut bus) = run_cpu(&setup, &[]);
    assert_eq!(bus.read(DATA), 0xFD, "RES 1 (IX+0)");
    assert_eq!(bus.read(F1) & F_MASK, 0x51, "RES leaves flags");

    // BIT 7,(IX-8): IX = DATA+8, operand at DATA = 00h -> Z=P/V=1, H=1.
    let mut setup = p3();
    setup.extend_from_slice(&poke(DATA, 0x00));
    setup.extend_from_slice(&[0xDD, 0x21, 0x08, 0x20, 0xDD, 0xCB, 0xF8, 0x47]);
    setup.extend_from_slice(&push_psw());
    let (_cpu, mut bus) = run_cpu(&setup, &[]);
    assert_eq!(bus.read(DATA), 0x00, "BIT 7 (IX-8) never writes");
    assert_eq!(
        bus.read(F1) & F_MASK,
        f(false, true, true, true, false),
        "BIT 7 flags"
    );
}

/// The item's already-executing list, asserted here too: JR / JR Z /
/// JR NZ / JR C / JR NC taken and not taken, DJNZ's loop, EXX and
/// EX AF,AF'.
#[test]
fn jr_djnz_exx_ex_af_family() {
    // JR NZ taken (P3: Z=0) over the trap.
    let body = [0x20, 0x03, 0xC3, 0x00, 0x00, 0x3E, 0xAA, 0xC3, 0x00, 0x00].to_vec();
    let (cpu, _) = run_cpu(&p3(), &body);
    assert_eq!(cpu.a(), 0xAA, "JR NZ taken");
    // JR NZ not taken (P1: Z=1) -> falls into the trap.
    let body = [0x20, 0x03, 0xC3, 0x00, 0x00, 0x3E, 0xAA, 0xC3, 0x00, 0x00].to_vec();
    let (cpu, _) = run_cpu(&p1(), &body);
    assert_eq!(cpu.a(), 0x00, "JR NZ not taken");
    // JR Z taken (P1).
    let body = [0x28, 0x03, 0xC3, 0x00, 0x00, 0x3E, 0xBB, 0xC3, 0x00, 0x00].to_vec();
    let (cpu, _) = run_cpu(&p1(), &body);
    assert_eq!(cpu.a(), 0xBB, "JR Z taken");
    // JR C taken (P1: C=1), JR NC not taken (P1), JR NC taken (P3),
    // JR C not taken (P3).
    let body = [0x38, 0x03, 0xC3, 0x00, 0x00, 0x3E, 0xCC, 0xC3, 0x00, 0x00].to_vec();
    let (cpu, _) = run_cpu(&p1(), &body);
    assert_eq!(cpu.a(), 0xCC, "JR C taken");
    let body = [0x30, 0x03, 0xC3, 0x00, 0x00, 0x3E, 0xDD, 0xC3, 0x00, 0x00].to_vec();
    let (cpu, _) = run_cpu(&p1(), &body);
    assert_eq!(cpu.a(), 0x00, "JR NC not taken");
    let body = [0x30, 0x03, 0xC3, 0x00, 0x00, 0x3E, 0xDD, 0xC3, 0x00, 0x00].to_vec();
    let (cpu, _) = run_cpu(&p3(), &body);
    assert_eq!(cpu.a(), 0xDD, "JR NC taken");
    let body = [0x38, 0x03, 0xC3, 0x00, 0x00, 0x3E, 0xCC, 0xC3, 0x00, 0x00].to_vec();
    let (cpu, _) = run_cpu(&p3(), &body);
    assert_eq!(cpu.a(), 0x01, "JR C not taken");

    // DJNZ: B = 3 -> loops until B = 0, then falls through.
    let body = [0x06, 0x03, 0x10, 0xFE, 0x3E, 0xBE, 0xC3, 0x00, 0x00].to_vec();
    let (cpu, _) = run_cpu(&[], &body);
    assert_eq!(cpu.a(), 0xBE, "DJNZ fell through");
    assert_eq!(cpu.b(), 0, "DJNZ ran B to 0");

    // EXX: B survives two swaps.
    let body = [0x06, 0x22, 0xD9, 0x06, 0x55, 0xD9, 0x78, 0xC3, 0x00, 0x00].to_vec();
    let (cpu, _) = run_cpu(&[], &body);
    assert_eq!(cpu.a(), 0x22, "EXX swapped and back");

    // EX AF,AF': A round-trips; the flag byte swaps with it (f2 = 0 ->
    // the hardwired-only byte 02h after one swap with P1's flags in).
    let body = [0x08, 0xF5, 0xC3, 0x00, 0x00].to_vec();
    let (cpu, mut bus) = run_cpu(&p1(), &body);
    assert_eq!(cpu.a(), 0x00, "EX AF,AF' swapped A with a2=0");
    assert_eq!(bus.read(F1), 0x00, "P1's flags moved to f2, f2=0 moved in");
    let body = [0x3E, 0x11, 0x08, 0x3E, 0x22, 0x08, 0xC3, 0x00, 0x00].to_vec();
    let (cpu, _) = run_cpu(&[], &body);
    assert_eq!(cpu.a(), 0x11, "EX AF,AF' round-trip");
}
