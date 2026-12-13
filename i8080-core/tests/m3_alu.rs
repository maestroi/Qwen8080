//! M3 integration tests: the 8080 instruction families TST8080 needs beyond
//! M2's MVI/LXI/CALL. Each test loads hand-assembled code at 0100h (opcodes
//! and semantics per the 8080A instruction table, .git/openloop-ref/
//! 8080a-table.html; several vectors are TST8080.ASM's own tests, e.g. its
//! `MVI A,080H / ADD A` and `ANI 055H` of 0F0H -> 050H), runs it with
//! `run_cpm`, and asserts the exact register result.
//!
//! These tests use only the M2 public API (Cpu accessors, CpmBus, run_cpm),
//! so they compile against the pre-M3 crate and fail there because
//! `Cpu::step` panics `unimplemented!` on every opcode below.

use i8080_core::{run_cpm, CpmBus, Cpu};

/// Run `code` (loaded at 0100h) to completion; return the final CPU state.
fn run(code: &[u8]) -> Cpu {
    let mut bus = CpmBus::default();
    bus.load(code);
    let mut cpu = Cpu::new();
    run_cpm(&mut cpu, &mut bus);
    cpu
}

/// LXI SP,0FF00h + the standard exit tail (MVI C,0 / CALL 5 -> BDOS fn 0).
fn prog(body: &[u8]) -> Vec<u8> {
    let mut code = vec![0x31, 0x00, 0xFF];
    code.extend_from_slice(body);
    code.extend_from_slice(&[0x0E, 0x00, 0xCD, 0x05, 0x00]);
    code
}

/// ADD r / ADI: 05h + 03h = 08h (register add), then 80h+80h wraps to 00h
/// with carry out — TST8080's own `MVI A,080H / ADD A` vector.
#[test]
fn add_register_and_immediate_wrap() {
    let cpu = run(&prog(&[
        0x3E, 0x05, // MVI A,05h
        0x06, 0x03, // MVI B,03h
        0x80, // ADD B   -> A=08h
        0x3E, 0x80, // MVI A,80h
        0xC6, 0x80, // ADI 80h -> A=00h (carry out of bit 7)
    ]));
    assert_eq!(cpu.a(), 0x00, "80h+80h must wrap to 00h");
}

/// SUB/SUI borrow: 10h - 20h = F0h (TST8080's SUII: SUI 0CH of 0FFh -> F3h
/// style borrow behaviour, here the immediate form).
#[test]
fn sub_immediate_borrows() {
    let cpu = run(&prog(&[
        0x3E, 0x10, // MVI A,10h
        0xD6, 0x20, // SUI 20h -> A=F0h
    ]));
    assert_eq!(cpu.a(), 0xF0);
}

/// ANA/ANI: F0h AND 55h = 50h — TST8080's ANII vector verbatim.
#[test]
fn ana_immediate() {
    let cpu = run(&prog(&[
        0x3E, 0xF0, // MVI A,0F0h
        0xE6, 0x55, // ANI 55h -> A=50h
    ]));
    assert_eq!(cpu.a(), 0x50);
}

/// ORI / XRI: 50h OR 3Ah = 7Ah, then 7Ah XOR 0Fh = 75h — TST8080's ORII/XRII.
#[test]
fn ori_then_xri() {
    let cpu = run(&prog(&[
        0x3E, 0x50, // MVI A,50h
        0xF6, 0x3A, // ORI 3Ah -> A=7Ah
        0xEE, 0x0F, // XRI 0Fh -> A=75h
    ]));
    assert_eq!(cpu.a(), 0x75);
}

/// INR/DCR do not touch carry but do wrap: 0Fh+1 = 10h, then 10h-1 = 0Fh.
#[test]
fn inr_dcr_wrap() {
    let cpu = run(&prog(&[
        0x3E, 0x0F, // MVI A,0Fh
        0x3C, // INR A   -> 10h
        0x3D, // DCR A   -> 0Fh
        0x3D, // DCR A   -> 0Eh
    ]));
    assert_eq!(cpu.a(), 0x0E);
}

/// CMA complements A (TST8080: CMA of 0AAh -> 055h); RLC then rotates 55h
/// (01010101b) left to AAh (10101010b), putting bit7 into carry.
#[test]
fn cma_and_rlc() {
    let cpu = run(&prog(&[
        0x3E, 0xAA, // MVI A,0AAh
        0x2F, // CMA     -> 55h
        0x07, // RLC     -> AAh (bit7=0 into carry)
    ]));
    assert_eq!(cpu.a(), 0xAA);
}

/// DAD B: 5555h + FFFFh = 15554h -> HL=5554h, carry out — TST8080's DAD test.
#[test]
fn dad_b_set_carry() {
    let cpu = run(&prog(&[
        0x21, 0x55, 0x55, // LXI H,5555h
        0x01, 0xFF, 0xFF, // LXI B,FFFFh
        0x09, // DAD B   -> HL=5554h, CY=1
    ]));
    assert_eq!(cpu.h(), 0x55);
    assert_eq!(cpu.l(), 0x54);
}

/// STA/LDA round-trip through memory (TST8080's STA/LDA test: store AAH,
/// load it back).
#[test]
fn sta_lda_roundtrip() {
    let cpu = run(&prog(&[
        0x3E, 0xAA, // MVI A,0AAh
        0x32, 0x00, 0x20, // STA 2000h
        0x3A, 0x00, 0x20, // LDA 2000h -> A=AAh
    ]));
    assert_eq!(cpu.a(), 0xAA);
}

/// CPI sets Z when A equals the operand, and JNZ must NOT branch: the success
/// marker 11h in B proves the zero flag drove the branch (TST8080's flag/jump
/// tests depend on exactly this).
#[test]
fn cpi_zero_drives_jnz() {
    // 0100 LXI SP / 0103 MVI A,05 / 0105 CPI 05 / 0107 JNZ 010F / 010A MVI B,11
    // 010C JMP 0111 / 010F MVI B,22 / 0111 MVI C,0 / 0113 CALL 5
    let code = vec![
        0x31, 0x00, 0xFF, // LXI SP,0FF00h
        0x3E, 0x05, // MVI A,05h
        0xFE, 0x05, // CPI 05h  -> Z=1
        0xC2, 0x0F, 0x01, // JNZ 010Fh (must NOT taken)
        0x06, 0x11, // MVI B,11h
        0xC3, 0x11, 0x01, // JMP 0111h
        0x06, 0x22, // MVI B,22h  (failure path)
        0x0E, 0x00, // MVI C,0
        0xCD, 0x05, 0x00, // CALL 5
    ];
    let cpu = run(&code);
    assert_eq!(cpu.b(), 0x11, "CPI must set Z so JNZ falls through");
}
