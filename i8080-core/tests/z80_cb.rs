//! M4 — the CB prefix group executes: every RLC/RRC/RL/RR/SLA/SRA/SLL/
//! SRL/SET/RES/BIT on every register (B,C,D,E,H,L,(HL),A) with its flag
//! effects, asserted register-and-flag by register.
//!
//! Ground truth: the Z80 CB group's documented flag table (Zilog UM0080,
//! the table every Z80 reference carries), scoped to the flags ZEXDOC's
//! own exerciser checks for these groups — its `rotz80` group uses flag
//! mask 0D7h (S,Z,H,P/V,N,C; .git/openloop-ref/zexdoc.z80 line 675) and
//! its `bitz80` group 053h (Z,H,N,C). Bit 1 (N) is hardwired to 1 in this
//! core's flag byte until M7 makes it real, and the undocumented X/Y bits
//! (3,5) are M7's, so the flag compares mask bit 1 out (F_MASK = 0D5h);
//! SET/RES compare the FULL byte (they must leave every flag untouched).
//!
//! Expected results/flags are computed from those documented rules for
//! chosen inputs, e.g. RLC 81h -> 03h with C=1 (bit 7 out), Z=0, S=0,
//! P/V=1 (two bits set, even parity), H=0; RL 81h with C-in=1 -> 03h,
//! with C-in=0 -> 02h; SLL 00h -> 01h (bit 0 forced to 1); BIT 7,00h
//! clears S, BIT 3,80h sets Z and P/V and H, C untouched.
//!
//! Each case is a tiny program at 0100h: preset flags, load the register,
//! the CB instruction, `MOV A,r` (no flag effect) so PUSH PSW lands the
//! result in A and the flags byte at 0FEFEh, then BDOS fn 0.

use i8080_core::{run_cpm, Bus, CpmBus, Cpu, CpuKind};

/// (HL) scratch byte for the memory-register cases.
const DATA: u16 = 0x2000;
/// S Z H P/V C — bit 1 (N) is hardwired 1 until M7; X/Y (bits 3,5) are M7.
const F_MASK: u8 = 0xD5;

/// Run `setup` + one CB instruction + observe; returns (result, flags byte).
fn run_body(setup: &[u8], cb: u8, mov: u8) -> (u8, u8) {
    let mut code = vec![0x31, 0x00, 0xFF]; // LXI SP,0FF00h
    code.extend_from_slice(setup);
    code.push(0xCB);
    code.push(cb);
    code.push(mov); // MOV A,r — MOV never touches flags
    code.push(0xF5); // PUSH PSW: A at 0FEFFh, flags at 0FEFEh
    code.extend_from_slice(&[0x0E, 0x00, 0xCD, 0x05, 0x00]); // MVI C,0 / CALL 5
    let mut bus = CpmBus::default();
    bus.load(&code);
    let mut cpu = Cpu::with_kind(CpuKind::Z80);
    run_cpm(&mut cpu, &mut bus);
    assert!(bus.halted, "the case never reached BDOS fn 0");
    (cpu.a(), bus.read(0xFEFE))
}

/// MVI r,v (r: 0=B..5=L, 7=A; 6=M is not an MVI target).
fn mvi(r: u8, v: u8) -> Vec<u8> {
    vec![0x06 + r * 8, v]
}

/// Load `v` into register r (6 = the (HL) byte via A + LXI H + MOV M,A).
fn setup_reg(r: u8, v: u8) -> Vec<u8> {
    if r == 6 {
        let mut s = vec![0x3E, v]; // MVI A,v
        s.extend_from_slice(&[0x21, DATA as u8, (DATA >> 8) as u8, 0x77]); // LXI H,DATA / MOV M,A
        s
    } else {
        mvi(r, v)
    }
}

// Flag presets — each a distinctive 8080-documented flag state:
// P1: f=57h (Z,AC,P,CY set, S=0) — MVI A,0FFh / ADI 01h (0FFh+01h=100h).
// P2: f=81h post-M7 (S,CY set, Z=0,AC=0,P=0; ADD leaves N=0, X/Y=0) —
// MVI A,0C0h / ADI 0C0h (=180h). (Pre-M7 the hardwired bit 1 made it 83h.)
// P3: f=02h (everything clear, C=0, AC=0) — MVI A,01h / ANI 01h.
fn p1() -> Vec<u8> {
    vec![0x3E, 0xFF, 0xC6, 0x01]
}
fn p2() -> Vec<u8> {
    vec![0x3E, 0xC0, 0xC6, 0xC0]
}
fn p3() -> Vec<u8> {
    vec![0x3E, 0x01, 0xE6, 0x01]
}

/// Documented result + carry-out of the eight shift/rotate ops on v.
fn expect_shift(fam: u8, v: u8, cin: bool) -> (u8, bool) {
    let v = u16::from(v);
    match fam {
        0 => ((((v << 1) | (v >> 7)) & 0xFF) as u8, v & 0x80 != 0), // RLC
        1 => ((((v >> 1) | (v << 7)) & 0xFF) as u8, v & 1 != 0),    // RRC
        2 => ((((v << 1) & 0xFF) | u16::from(cin)) as u8, v & 0x80 != 0), // RL
        3 => (
            (((v >> 1) & 0x7F) | (u16::from(cin) << 7)) as u8,
            v & 1 != 0,
        ), // RR
        4 => (((v << 1) & 0xFF) as u8, v & 0x80 != 0),              // SLA
        5 => ((((v >> 1) | (v & 0x80)) & 0xFF) as u8, v & 1 != 0),  // SRA
        6 => (((v << 1) | 1) as u8, v & 0x80 != 0),                 // SLL (undocumented SHL)
        _ => ((v >> 1) as u8, v & 1 != 0),                          // SRL
    }
}

/// Documented flags of the shift/rotate family: S/Z/P/V from the result,
/// H=0, C = the bit shifted out.
fn expect_shift_flags(res: u8, c: bool) -> u8 {
    u8::from(res & 0x80 != 0) * 0x80
        + u8::from(res == 0) * 0x40
        + u8::from(res.count_ones().is_multiple_of(2)) * 0x04
        + u8::from(c)
}

fn shift_case(fam: u8, r: u8, v: u8, cin: bool, preset: Vec<u8>, tag: &str) {
    let mut setup = preset;
    setup.extend_from_slice(&setup_reg(r, v));
    let (a, f) = run_body(&setup, fam << 3 | r, 0x78 + r);
    let (res, c) = expect_shift(fam, v, cin);
    assert_eq!(a, res, "{tag}: result (fam {fam}, reg {r}, v {v:02X})");
    let want = expect_shift_flags(res, c);
    assert_eq!(
        f & F_MASK,
        want,
        "{tag}: flags (fam {fam}, reg {r}, v {v:02X}: got {f:02X}, want {want:02X})"
    );
}

/// All eight shift/rotate families on all eight registers, carry-in/out
/// exercised (preset P1: C=1 in, AC=1 out — H must be cleared, C rewritten).
#[test]
fn shift_rotate_families_all_registers() {
    for fam in 0..8u8 {
        for r in 0..8u8 {
            shift_case(fam, r, 0x81, true, p1(), "81h");
        }
    }
}

/// Edge inputs per family on A: 00h (zero result, C=0, preset P3 C=0 in)
/// and 80h (carry-out 1, Z=1 for the left ops, preset P1).
#[test]
fn shift_rotate_edge_values() {
    for fam in 0..8u8 {
        shift_case(fam, 7, 0x00, false, p3(), "00h");
        shift_case(fam, 7, 0x80, true, p1(), "80h");
    }
}

/// RL/RR rotate through carry: the same input with C-in 1 vs 0 must differ
/// in the entering bit (and only there), on two registers.
#[test]
fn rotate_through_carry_in() {
    for r in [0u8, 6] {
        shift_case(2, r, 0x81, true, p1(), "RL cin=1");
        shift_case(2, r, 0x81, false, p3(), "RL cin=0");
        shift_case(3, r, 0x02, true, p1(), "RR cin=1");
        shift_case(3, r, 0x02, false, p3(), "RR cin=0");
    }
}

/// SET/RES on all eight registers: the bit flips, EVERY flag is untouched
/// (preset P2 leaves the full byte 81h post-M7 — ADD left N=0, X/Y=0 —
/// compared unmasked).
#[test]
fn set_res_all_registers_flags_untouched() {
    for r in 0..8u8 {
        let mut setup = p2();
        setup.extend_from_slice(&setup_reg(r, 0x00));
        let (a, f) = run_body(&setup, 0xC0 | (3 << 3) | r, 0x78 + r);
        assert_eq!(a, 0x08, "SET 3 of 00h, reg {r}");
        assert_eq!(f, 0x81, "SET 3 must leave flags untouched, reg {r}");

        let mut setup = p2();
        setup.extend_from_slice(&setup_reg(r, 0xFF));
        let (a, f) = run_body(&setup, 0x80 | (3 << 3) | r, 0x78 + r);
        assert_eq!(a, 0xF7, "RES 3 of 0FFh, reg {r}");
        assert_eq!(f, 0x81, "RES 3 must leave flags untouched, reg {r}");
    }
}

/// BIT on all eight registers and all eight bit positions, two presets:
/// P3 (all clear: C=0, AC=0, S=0) and P2 (S=1, C=1). BIT rewrites Z/P-V
/// (=!bit) and H (=1), never C; S only changes on bit 7.
#[test]
fn bit_all_registers_all_bits() {
    for r in 0..8u8 {
        for b in 0..8u8 {
            // v=80h, preset P3: bit 7 -> Z=0,PV=0,S=1; bits 0-6 -> Z=1,PV=1,S=0.
            let mut setup = p3();
            setup.extend_from_slice(&setup_reg(r, 0x80));
            let (a, f) = run_body(&setup, 0x40 | (b << 3) | r, 0x78 + r);
            assert_eq!(a, 0x80, "BIT {b} must not change the register, reg {r}");
            let want = 0x10 // H=1 (N bit masked out of both sides)
                + u8::from(b != 7) * 0x44 // Z=1, P/V=1 for the zero bits
                + u8::from(b == 7) * 0x80; // S = the tested bit 7
            assert_eq!(f & F_MASK, want, "BIT {b} of 80h, reg {r}");

            // v=00h, preset P2 (S=1, C=1): all bits zero -> Z=1,PV=1,H=1;
            // bit 7 clears S, bits 0-6 keep S=1; C stays 1 everywhere.
            let mut setup = p2();
            setup.extend_from_slice(&setup_reg(r, 0x00));
            let (a, f) = run_body(&setup, 0x40 | (b << 3) | r, 0x78 + r);
            assert_eq!(a, 0x00, "BIT {b} of 00h, reg {r}");
            let want = 0xD5 // S(kept for b<7), H, Z, P/V, C kept
                - u8::from(b == 7) * 0x80; // S = the tested bit (0 here)
            assert_eq!(f & F_MASK, want, "BIT {b} of 00h, reg {r}");
        }
    }
}
