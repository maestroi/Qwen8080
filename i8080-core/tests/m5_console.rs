//! M5 console behaviour: the emulated CP/M console is a terminal, and a
//! terminal shows nothing for NUL (00h) — so BDOS fn 2/9 must not record it.
//!
//! Why this matters (the M5 handoff): CPUTEST.COM checks the CP/M command
//! tail at 0080h against `04 20 4C 4F 47` (" LOG") at 214Fh; on a tail-less
//! run the check fails and CPUTEST "prints" E=0 six times through the
//! fn 2 wrapper at 20BDh — six NUL bytes before its banner. The known-good
//! reference trace (superzazu/8080 README, the source of GOAL.md's pass
//! texts, `.git/openloop-ref/superzazu-README.md`) shows CPUTEST's output
//! with no NULs, and `./checks/m05.sh` greps the output — raw NULs make
//! grep treat the log as binary and find nothing. CR, LF and BEL are real
//! terminal characters and must still be recorded.
//!
//! Opcode bytes are the ones verified in m2_bdos.rs against TST8080.PRN:
//!   LXI SP,0FF00h = 31 00 FF   MVI C,2 = 0E 02   MVI E,dd = 1E dd
//!   MVI C,9 = 0E 09   MVI C,0 = 0E 00   CALL 0005h = CD 05 00
//!   LXI D,0110h = 11 10 01
//! Red against the pre-fix `run_cpm`, which recorded every fn 2/9 byte
//! including NUL.

use i8080_core::{run_cpm, CpmBus, Cpu};

/// A program that prints NUL, CR, LF, BEL and 'A' with BDOS fn 2 (the
/// character in E), then exits with fn 0. Only the characters a terminal
/// would show may reach the console stream: the NUL is dropped, CR/LF/BEL/'A'
/// are kept, in order.
#[test]
fn fn2_skips_nul_and_keeps_other_characters() {
    let code: &[u8] = &[
        0x31, 0x00, 0xFF, // 0100: LXI SP,0FF00h
        0x0E, 0x02, // 0103: MVI C,2   -> BDOS fn 2
        0x1E, 0x00, // 0105: MVI E,00  (NUL — must not be recorded)
        0xCD, 0x05, 0x00, // 0107: CALL 0005h
        0x0E, 0x02, // 010A: MVI C,2
        0x1E, 0x0D, // 010C: MVI E,0D  (CR — recorded)
        0xCD, 0x05, 0x00, // 010E: CALL 0005h
        0x0E, 0x02, // 0111: MVI C,2
        0x1E, 0x0A, // 0113: MVI E,0A  (LF — recorded)
        0xCD, 0x05, 0x00, // 0115: CALL 0005h
        0x0E, 0x02, // 0118: MVI C,2
        0x1E, 0x07, // 011A: MVI E,07  (BEL — recorded)
        0xCD, 0x05, 0x00, // 011C: CALL 0005h
        0x0E, 0x02, // 011F: MVI C,2
        0x1E, 0x41, // 0121: MVI E,41  ('A' — recorded)
        0xCD, 0x05, 0x00, // 0123: CALL 0005h
        0x0E, 0x00, // 0126: MVI C,0   -> exit
        0xCD, 0x05, 0x00, // 0128: CALL 0005h
    ];
    let mut bus = CpmBus::default();
    bus.load(code);
    let mut cpu = Cpu::new();
    run_cpm(&mut cpu, &mut bus);
    assert!(bus.halted, "BDOS fn 0 must halt the program");
    assert_eq!(
        bus.out,
        vec![0x0D, 0x0A, 0x07, b'A'],
        "NUL swallowed; CR, LF, BEL and 'A' kept, in order"
    );
}

/// BDOS fn 9 prints the `$`-terminated string at DE; a NUL inside the string
/// is terminal-invisible too and must not be recorded ("HI", NUL, "!" -> "HI!").
#[test]
fn fn9_does_not_record_nul_inside_the_string() {
    let code: &[u8] = &[
        0x31, 0x00, 0xFF, // 0100: LXI SP,0FF00h
        0x11, 0x10, 0x01, // 0103: LXI D,0110h -> message
        0x0E, 0x09, // 0106: MVI C,9   -> BDOS fn 9
        0xCD, 0x05, 0x00, // 0108: CALL 0005h
        0x0E, 0x00, // 010B: MVI C,0   -> exit
        0xCD, 0x05, 0x00, // 010D: CALL 0005h
        b'H', b'I', 0x00, b'!', b'$', // 0110: "HI<NUL>!$"
    ];
    let mut bus = CpmBus::default();
    bus.load(code);
    let mut cpu = Cpu::new();
    run_cpm(&mut cpu, &mut bus);
    assert!(bus.halted);
    assert_eq!(
        bus.out, b"HI!",
        "NUL inside the fn 9 string is not recorded"
    );
}
