//! M2 integration test: embedded 8080 machine code loads at 0100h on a
//! `CpmBus` and runs through BDOS `CALL 0005h`; the test asserts the exact
//! characters BDOS fn 2/9 print into `CpmBus.out`.
//!
//! Every opcode byte below is checked against the reference byte listings
//! (TST8080.PRN, not committed):
//!   MVI C,9  = 0E09 (PRN 014D)   MVI C,2 = 0E02 (PRN 0154)
//!   MVI E,dd = 1Edd (PRN 0370)   CALL    = CD lo hi (PRN 014F: CD0500)
//!   LXI rp   = 00rp0001, low byte first (PRN 01B5: 31BD07 = LXI SP,07BD)
//! The fn 9 message is TST8080.ASM's `OKCPU: DB 0DH,0AH,' CPU IS
//! OPERATIONAL$'` (GOAL.md: TST8080 prints "CPU IS OPERATIONAL"); fn 9
//! prints the `$`-terminated string at DE (cpm-bdos.html, function 9).

use i8080_core::{run_cpm, CpmBus, Cpu};

/// TST8080.ASM's OKCPU string bytes: CR LF, space, "CPU IS OPERATIONAL", $
/// — without the $ terminator, this is what fn 9 must print.
const OKCPU_PRINTED: &[u8] = b"\r\n CPU IS OPERATIONAL";

/// BDOS fn 9: print the `$`-terminated string at DE (the OKCPU message).
#[test]
fn bdos_fn9_prints_dollar_string_at_de() {
    let code: &[u8] = &[
        0x31, 0x00, 0xFF, // 0100: LXI SP,0FF00h (stack; TST8080 assumes CALL+LXI SP work)
        0x11, 0x10, 0x01, // 0103: LXI D,0110h  -> message
        0x0E, 0x09, // 0106: MVI C,9      -> BDOS fn 9
        0xCD, 0x05, 0x00, // 0108: CALL 0005h
        0x0E, 0x00, // 010B: MVI C,0      -> exit
        0xCD, 0x05, 0x00, // 010D: CALL 0005h
        0x0D, 0x0A, b' ', b'C', b'P', b'U', b' ', b'I', b'S', b' ', // 0110: OKCPU message
        b'O', b'P', b'E', b'R', b'A', b'T', b'I', b'O', b'N', b'A', b'L', b'$',
    ];
    let mut bus = CpmBus::default();
    bus.load(code);
    let mut cpu = Cpu::new();
    run_cpm(&mut cpu, &mut bus);
    assert_eq!(bus.out, OKCPU_PRINTED);
    assert!(bus.halted, "BDOS fn 0 must halt the program");
}

/// BDOS fn 2: print the character in register E.
#[test]
fn bdos_fn2_prints_char_in_e() {
    let code: &[u8] = &[
        0x31, 0x00, 0xFF, // 0100: LXI SP,0FF00h
        0x1E, b'H', // 0103: MVI E,'H'
        0x0E, 0x02, // 0105: MVI C,2      -> BDOS fn 2
        0xCD, 0x05, 0x00, // 0107: CALL 0005h
        0x0E, 0x00, // 010A: MVI C,0      -> exit
        0xCD, 0x05, 0x00, // 010C: CALL 0005h
    ];
    let mut bus = CpmBus::default();
    bus.load(code);
    let mut cpu = Cpu::new();
    run_cpm(&mut cpu, &mut bus);
    assert_eq!(bus.out, b"H");
    assert!(bus.halted);
}

/// The whole ladder in one program: fn 9 prints the OKCPU message, fn 2
/// prints '!', fn 0 halts — exact printed characters, in order.
#[test]
fn fn9_then_fn2_then_exit_print_exact_characters() {
    let code: &[u8] = &[
        0x31, 0x00, 0xFF, // 0100: LXI SP,0FF00h
        0x11, 0x17, 0x01, // 0103: LXI D,0117h  -> message
        0x0E, 0x09, // 0106: MVI C,9
        0xCD, 0x05, 0x00, // 0108: CALL 0005h
        0x1E, b'!', // 010B: MVI E,'!'
        0x0E, 0x02, // 010D: MVI C,2
        0xCD, 0x05, 0x00, // 010F: CALL 0005h
        0x0E, 0x00, // 0112: MVI C,0
        0xCD, 0x05, 0x00, // 0114: CALL 0005h   -> halt
        0x0D, 0x0A, b' ', b'C', b'P', b'U', b' ', b'I', b'S', b' ', // 0117: OKCPU message
        b'O', b'P', b'E', b'R', b'A', b'T', b'I', b'O', b'N', b'A', b'L', b'$',
    ];
    let mut bus = CpmBus::default();
    bus.load(code);
    let mut cpu = Cpu::new();
    run_cpm(&mut cpu, &mut bus);
    let mut expected = OKCPU_PRINTED.to_vec();
    expected.push(b'!');
    assert_eq!(bus.out, expected);
    assert!(bus.halted);
}
