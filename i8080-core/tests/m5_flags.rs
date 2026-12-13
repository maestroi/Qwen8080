//! M5 integration tests: the 8080 hardware flag model, one behaviour.
//!
//! Expected values come from references, not from this emulator's output:
//! - Intel 8080/8085 Assembly Language Programming Manual (the reference
//!   PDF's DAA example, 3-19: 93h+08h=9Bh -> DAA -> 01h with CY and AC set;
//!   ch.1 flag note: "The 8080 logical AND instructions set the [auxiliary
//!   carry] flag to reflect the logical OR of bit 3 of the values involved
//!   in the AND operation" — ANA/ANI only),
//! - .git/openloop-ref/8080a-table.html: "AC ... set if the instruction
//!   caused a carry out of bit 3 and into bit 4"; subtraction is two's
//!   complement addition, so AC after SUB/CMP is the *no-borrow* of bit 3,
//! - CPUTEST.COM's own expected flag bytes (Supersoft Diagnostics II, run
//!   against real silicon): test 0011H expects AC=1 after `DCR B` with
//!   B=02h (f should be 56H-shaped, AC set), test 0067H expects DAA of
//!   A=00h with AC=1 to clear AC (f 06H, not 16H).  Its record table
//!   (decoded at 3D19h+) also pins the logic-op AC: ANA B(00h,F9h) leaves
//!   f=56H (AC=1, a3|b3) while ANA A(00h,00h) gives f=46H (AC=0); the XRA
//!   and ORA records all show AC=0 (e.g. XRA B(00h,F9h) -> f=86H,
//!   ORA C..A with F9h operands leave the snapshot unchanged),
//! - TST8080's `MVI A,09AH / DAA` -> A=00h, CY=1 (already green in M3).
//!
//! They use only the pre-M5 public API (Cpu accessors, CpmBus, run_cpm, Bus),
//! so they compile against the old crate and fail there on the AC semantics.

use i8080_core::{run_cpm, Bus, CpmBus, Cpu};

/// Run `body` at 0100h with SP=0FF00h, ending in `PUSH PSW` then the BDOS
/// exit tail; return (A, PSW flags byte) — the flags byte lands at 0FEFEh
/// (PUSH PSW stores A at 0FEFFh, flags at 0FEFEh).
fn run_flags(body: &[u8]) -> (u8, u8) {
    let mut bus = CpmBus::default();
    let mut code = vec![0x31, 0x00, 0xFF]; // LXI SP,0FF00h
    code.extend_from_slice(body);
    code.push(0xF5); // PUSH PSW
    code.extend_from_slice(&[0x0E, 0x00, 0xCD, 0x05, 0x00]); // MVI C,0 / CALL 5
    bus.load(&code);
    let mut cpu = Cpu::new();
    run_cpm(&mut cpu, &mut bus);
    (cpu.a(), bus.read(0xFEFE))
}

const S: u8 = 0x80;
const Z: u8 = 0x40;
const AC: u8 = 0x10;
const P: u8 = 0x04;
const ONE: u8 = 0x02; // bit 1 is hardwired to 1
const CY: u8 = 0x01;

/// ADD: AC = carry out of bit 3 (manual/8080a-table). 0Fh+01h = 10h, AC set.
#[test]
fn add_ac_is_carry_out_of_bit3() {
    let (a, f) = run_flags(&[0x3E, 0x0F, 0xC6, 0x01]); // MVI A,0Fh / ADI 01h
    assert_eq!(
        (a, f),
        (0x10, AC | ONE),
        "ADI 0Fh+01h: A=10h AC=1 (P=0, odd)"
    );
}

/// ADD: no carry out of bit 3 -> AC clear. 01h+01h = 02h.
#[test]
fn add_ac_clear_without_bit3_carry() {
    let (a, f) = run_flags(&[0x3E, 0x01, 0xC6, 0x01]); // MVI A,01h / ADI 01h
    assert_eq!((a, f), (0x02, ONE), "ADI 01h+01h: A=02h AC=0");
}

/// ADC feeds the carry flag into the bit-3 carry too: 0Fh+01h+CY(1)=11h.
#[test]
fn adc_ac_includes_carry_in() {
    let (a, f) = run_flags(&[0x3E, 0x0F, 0x37, 0xCE, 0x01]); // MVI A,0Fh / STC / ACI 01h
    assert_eq!((a, f), (0x11, AC | P | ONE), "ACI: A=11h AC=1 CY=0");
}

/// SUB/SUI: AC = NO borrow out of bit 3 (two's complement addition carry).
/// 2Fh-01h = 2Eh: lower nibble F >= 1, no borrow -> AC=1.
#[test]
fn sui_ac_no_borrow_sets_ac() {
    let (a, f) = run_flags(&[0x3E, 0x2F, 0xD6, 0x01]); // MVI A,2Fh / SUI 01h
    assert_eq!((a, f), (0x2E, AC | P | ONE), "SUI: A=2Eh AC=1 (no borrow)");
}

/// 20h-0Fh = 11h borrows out of bit 3 (0 < F) -> AC=0 under the hardware
/// model (the old code set AC on borrow — inverted).
#[test]
fn sui_ac_borrow_clears_ac() {
    let (a, f) = run_flags(&[0x3E, 0x20, 0xD6, 0x0F]); // MVI A,20h / SUI 0Fh
    assert_eq!((a, f), (0x11, P | ONE), "SUI: A=11h AC=0 (borrow)");
}

/// CMP: same no-borrow AC model; 2Fh vs 01h -> AC=1, A unchanged.
/// Result 2Eh (S=0 Z=0 P=1 even, CY=0) sets the flags; P comes from the
/// subtraction result, not from A.
#[test]
fn cmp_ac_no_borrow() {
    let (a, f) = run_flags(&[0x3E, 0x2F, 0x06, 0x01, 0xB8]); // MVI A,2Fh / MVI B,01h / CMP B
    assert_eq!((a, f), (0x2F, AC | P | ONE), "CMP: A unchanged, AC=1 P=1");
}

/// CMP with borrow: 20h vs 2Fh -> CY=1, AC=0. Result F1h: S=1, P=0 (five
/// ones), so f = S|ONE|CY.
#[test]
fn cmp_ac_borrow() {
    let (a, f) = run_flags(&[0x3E, 0x20, 0x06, 0x2F, 0xB8]); // MVI A,20h / MVI B,2Fh / CMP B
    assert_eq!((a, f), (0x20, S | ONE | CY), "CMP: CY=1 AC=0 S=1");
}

/// SBI borrows the carry flag as well: 20h-0Fh-1 = 10h, bit-3 borrow
/// (0 < F+1) -> AC=0.
#[test]
fn sbi_ac_with_carry_in() {
    let (a, f) = run_flags(&[0x3E, 0x20, 0x37, 0xDE, 0x0F]); // MVI A,20h / STC / SBI 0Fh
    assert_eq!((a, f), (0x10, ONE), "SBI: A=10h AC=0");
}

/// SBI without borrow: 2Fh-01h = 2Eh -> AC=1.
#[test]
fn sbi_ac_no_borrow() {
    let (a, f) = run_flags(&[0x3E, 0x2F, 0xDE, 0x01]); // MVI A,2Fh / SBI 01h
    assert_eq!((a, f), (0x2E, AC | P | ONE), "SBI: A=2Eh AC=1");
}

/// INR: AC = carry out of bit 3. 0Fh+1 = 10h -> AC=1, CY untouched.
#[test]
fn inr_ac_carry_bit3() {
    let (a, f) = run_flags(&[0x06, 0x0F, 0x04]); // MVI B,0Fh / INR B
    assert_eq!((a, f), (0x00, AC | ONE), "INR B: AC=1 (bit-3 carry)");
}

/// DCR: AC = NO borrow out of bit 3. B=02h -> 01h: no borrow -> AC=1.
/// This is CPUTEST test 0011H's expectation (f should contain 56H-shaped
/// AC, the old code gave 46H).
#[test]
fn dcr_ac_no_borrow() {
    let (a, f) = run_flags(&[0x06, 0x02, 0x05]); // MVI B,02h / DCR B
    assert_eq!((a, f), (0x00, AC | ONE), "DCR B: B=01h AC=1");
}

/// DCR with lower nibble 0 borrows: 00h -> FFh, AC=0, S=1, P=1 (8 ones).
#[test]
fn dcr_ac_borrow() {
    let (a, f) = run_flags(&[0x06, 0x00, 0x05]); // MVI B,00h / DCR B
    assert_eq!((a, f), (0x00, S | P | ONE), "DCR B: B=FFh AC=0 S=1");
}

/// DCR M (memory operand) uses the same model: [HL]=02h -> 01h, AC=1.
#[test]
fn dcr_m_ac_no_borrow() {
    let (a, f) = run_flags(&[0x21, 0x00, 0xC0, 0x36, 0x02, 0x35]); // LXI H,0C000h / MVI M,02h / DCR M
    assert_eq!((a, f), (0x00, AC | ONE), "DCR M: AC=1");
}

/// DAA, Intel manual's own example (3-19): 93h+08h=9Bh, DAA -> 01h with
/// CY=1 and AC=1 ("both the carry and auxiliary carry flags are set ON").
#[test]
fn daa_manual_example() {
    let (a, f) = run_flags(&[0x3E, 0x93, 0x06, 0x08, 0x80, 0x27]); // MVI A,93h / MVI B,08h / ADD B / DAA
    assert_eq!((a, f), (0x01, AC | CY | ONE), "DAA 9Bh -> 01h, CY=1 AC=1");
}

/// DAA clears AC when the first correction produced no bit-3 carry:
/// A=00h with AC=1 (from INR 0FFh) -> DAA -> A=06h, AC=0. This is CPUTEST
/// test 0067H's expectation (f 06H, the old code kept AC and gave 16H).
#[test]
fn daa_clears_ac_without_bit3_carry() {
    let (a, f) = run_flags(&[0x3E, 0xFF, 0x3C, 0x27]); // MVI A,FFh / INR A / DAA
    assert_eq!((a, f), (0x06, P | ONE), "DAA of 00h/AC=1 -> 06h AC=0");
}

/// DAA with CY set forces the upper-nibble step even when the nibble is
/// <= 9 (manual step 2: "or if the carry flag is ON"): 25h + CY -> 85h.
#[test]
fn daa_carry_in_forces_upper_adjustment() {
    let (a, f) = run_flags(&[0x3E, 0x25, 0x37, 0x27]); // MVI A,25h / STC / DAA
    assert_eq!((a, f), (0x85, S | CY | ONE), "DAA 25h/CY=1 -> 85h, AC=0");
}

/// PSW normalisation the CPUTEST/EXM oracles demand: bit 1 hardwired to 1,
/// bits 3 and 5 always 0. 0FFh+01h: A=00h, Z=1, AC=1, CY=1, P=1 -> 57h.
#[test]
fn psw_bit_normalisation() {
    let (_, f) = run_flags(&[0x3E, 0xFF, 0xC6, 0x01]); // MVI A,FFh / ADI 01h
    assert_eq!(f, Z | AC | P | ONE | CY, "PSW byte 57h: bit1=1 bit3=bit5=0");
    assert_eq!(f & 0x28, 0, "bits 3 and 5 are zero in the PSW byte");
}

/// ANA: AC = logical OR of bit 3 of the two operands (8080 hardware; CPUTEST
/// test 01A7H's record expects f=56H after `ANA B` with A=00h, B=F9h — AC=1
/// because bit 3 of B is set; clearing AC gave 46H and the failure).
#[test]
fn ana_ac_is_or_of_operand_bit3s() {
    let (a, f) = run_flags(&[0x3E, 0x00, 0x06, 0xF9, 0xA0]); // MVI A,00h / MVI B,F9h / ANA B
    assert_eq!(
        (a, f),
        (0x00, Z | AC | P | ONE),
        "ANA B(00h,F9h): A=00h AC=1 -> 56h"
    );
}

/// ANI uses the same model: A=00h AND F9h -> AC=1 (bit 3 of the operand).
#[test]
fn ani_ac_is_or_of_operand_bit3s() {
    let (a, f) = run_flags(&[0x3E, 0x00, 0xE6, 0xF9]); // MVI A,00h / ANI F9h
    assert_eq!(
        (a, f),
        (0x00, Z | AC | P | ONE),
        "ANI F9h: A=00h AC=1 -> 56h"
    );
}

/// ORA: A=55h OR 55h -> bit 3 of both operands is 0 -> AC=0. This is
/// TST8080's `ORA A ;RE-SET AUXILIARY CARRY` before DAA: AC must be 0 or
/// the following DAA yields 5Bh instead of 55h.
#[test]
fn ora_a_clears_ac_for_daa() {
    let (a, f) = run_flags(&[0x3E, 0x55, 0xB7]); // MVI A,55h / ORA A
    assert_eq!(
        (a, f),
        (0x55, P | ONE),
        "ORA A(55h): AC=0 (TST8080 DAA precondition)"
    );
}

/// ORI resets AC even when an operand bit is set: 55h OR AAh -> FFh, AC=0.
/// CPUTEST's record table shows the 8080 resets AC for OR/XOR (XRA B with
/// A=00h, B=F9h expects f=86h = S|P|ONE; ORA C..A with F9h operands expect
/// no change at all, i.e. AC stays 0).  Intel manual ch.1 only specifies
/// the OR-of-bit-3s rule for the AND instructions.
#[test]
fn ori_ac_is_reset() {
    let (a, f) = run_flags(&[0x3E, 0x55, 0xF6, 0xAA]); // MVI A,55h / ORI AAh
    assert_eq!((a, f), (0xFF, S | P | ONE), "ORI AAh: A=FFh AC=0 -> 86h");
}

/// XRA resets AC too: 0Fh XOR F0h -> FFh, AC=0 (CPUTEST XRA records).
#[test]
fn xra_ac_is_reset() {
    let (a, f) = run_flags(&[0x3E, 0x0F, 0x06, 0xF0, 0xA8]); // MVI A,0Fh / MVI B,F0h / XRA B
    assert_eq!(
        (a, f),
        (0xFF, S | P | ONE),
        "XRA B(0Fh,F0h): A=FFh AC=0 -> 86h"
    );
}

/// XRI resets AC: 0Fh XOR 0Fh -> 00h, AC=0, Z=1 P=1 -> 46h.
#[test]
fn xri_ac_is_reset() {
    let (a, f) = run_flags(&[0x3E, 0x0F, 0xEE, 0x0F]); // MVI A,0Fh / XRI 0Fh
    assert_eq!((a, f), (0x00, Z | P | ONE), "XRI 0Fh: A=00h AC=0 -> 46h");
}

/// ORA with bit 3 set in BOTH operands still resets AC: F9h OR F9h -> F9h,
/// AC=0.  This is CPUTEST's ORA C..A records: with A=F9h and operand F9h the
/// register snapshot shows no change at all (f stays 86h), so AC must be 0 —
/// an OR-of-bit-3s model would give 96h and fail those tests.
#[test]
fn ora_ac_reset_with_both_bit3s_set() {
    let (a, f) = run_flags(&[0x3E, 0xF9, 0x06, 0xF9, 0xB0]); // MVI A,F9h / MVI B,F9h / ORA B
    assert_eq!(
        (a, f),
        (0xF9, S | P | ONE),
        "ORA B(F9h,F9h): A=F9h AC=0 -> 86h"
    );
}

/// XRA with bit 3 set in BOTH operands resets AC: F9h XOR F9h -> 00h, AC=0.
/// CPUTEST's XRA C record: A=F9h ^ C=F9h -> A=00h, f=46h (Z|P|ONE).
#[test]
fn xra_ac_reset_with_both_bit3s_set() {
    let (a, f) = run_flags(&[0x3E, 0xF9, 0x06, 0xF9, 0xA8]); // MVI A,F9h / MVI B,F9h / XRA B
    assert_eq!(
        (a, f),
        (0x00, Z | P | ONE),
        "XRA B(F9h,F9h): A=00h AC=0 -> 46h"
    );
}
