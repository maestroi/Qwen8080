//! M3 — the smallest Z80 program runs: a hand-written program of a couple
//! dozen instructions using `EX AF,AF'`, `EXX`, `JR`/`DJNZ`, one `LDIR`,
//! one `ED 67` (the fixture's swapped RRD slot) and one `NEG`, embedded as
//! machine code below, loaded at 0100h and run through `run_cpm` on the
//! Z80 core, printing its exact expected BDOS text.
//!
//! Opcode bytes per the Z80 map (EX AF,AF'=08, DJNZ=10, JR=18/28, EXX=D9,
//! LDIR=EDB0, RLD=ED67, NEG=ED44; the JR=18 slot is the one ZEXDOC's
//! rot8080 group uses, .git/openloop-ref/zexdoc.z80). The expected text is
//! what correct execution of exactly this program prints, step by step:
//!
//! - `XOR A` sets Z=1; `EX AF,AF'` swaps the fresh flags with f'=0, so Z
//!   becomes 0 and `JR Z` is NOT taken -> prints `Y` (an 8080 core leaves
//!   08/D9/10/18/ED as no-ops and prints `N` + garbage instead).
//! - `DJNZ` prints `.....` five times.
//! - `LDIR` copies `LDIR OK$` to BUF; `LXI D,BUF` + fn 9 print `LDIR OK`
//!   (LDIR leaves DE at BUF+8, so DE is reloaded — the trace caught it).
//! - `EXX` moves MSG2's address into HL', the main HL is clobbered, `EXX`
//!   brings it back; fn 9 prints `EXX WORKS` (a no-op EXX prints garbage).
//! - `ED 67` — the fixture ZEXDOC's hardware swaps the RLD/RRD ops, so
//!   ED 67 performs the RRD rotation: A=34H, (HL)=12H gives A=32H -> fn 2
//!   prints `2` (pinned by the ROM's rld group CRC 955ba326).
//! - `NEG` with A=8EH gives 72H -> fn 2 prints `r`.
//! - `MVI C,0` + `CALL 5` halts.

use i8080_core::{run_cpm, CpmBus, Cpu, CpuKind};

const PROG: &[u8] = &[
    // 0100: LD SP,0FFFFH
    0x31, 0xFF, 0xFF, // 0103: XOR A          (Z=1)
    0xAF, // 0104: EX AF,AF'      (flags <- f'=0: Z=0, A <- 0)
    0x08, // 0105: JR Z,010B      (not taken: Z=0)
    0x28, 0x04, // 0107: MVI E,'Y'
    0x1E, b'Y', // 0109: JR 010D
    0x18, 0x02, // 010B: MVI E,'N'      (reached only if EX AF,AF' did nothing)
    0x1E, b'N', // 010D: MVI C,2 ; CALL 5 -> print E ('Y')
    0x0E, 0x02, 0xCD, 0x05, 0x00, // 0112: MVI B,5        (DJNZ counter)
    0x06, 0x05, // 0114: MVI E,'.' ; MVI C,2 ; CALL 5   (loop head)
    0x1E, b'.', 0x0E, 0x02, 0xCD, 0x05, 0x00,
    // 011B: DJNZ 0114      (0114-011D = -9 = F7)
    0x10, 0xF7, // 011D: LXI H,SRC(015A) ; LXI D,BUF(0162) ; LXI B,8 ; LDIR
    0x21, 0x5A, 0x01, 0x11, 0x62, 0x01, 0x01, 0x08, 0x00, 0xED, 0xB0,
    // 0128: LXI D,BUF(0162) again (LDIR left DE at BUF+8) ; MVI C,9 ;
    // CALL 5 -> print BUF ("LDIR OK")
    0x11, 0x62, 0x01, 0x0E, 0x09, 0xCD, 0x05, 0x00,
    // 0130: LXI H,MSG2(0172) ; EXX ; MVI H,0 (clobber main HL) ; EXX
    0x21, 0x72, 0x01, 0xD9, 0x26, 0x00, 0xD9,
    // 0137: MOV D,H ; MOV E,L ; MVI C,9 ; CALL 5 -> print MSG2
    0x54, 0x5D, 0x0E, 0x09, 0xCD, 0x05, 0x00,
    // 013E: LXI H,RLDVAL(017C) ; MVI A,34H ; ED 67 = RRD op
    // (A=32H,(HL)=41H)
    0x21, 0x7C, 0x01, 0x3E, 0x34, 0xED, 0x67,
    // 0145: MOV E,A ; MVI C,2 ; CALL 5 -> print '2'
    0x5F, 0x0E, 0x02, 0xCD, 0x05, 0x00, // 014B: MVI A,8EH ; NEG (A=72H)
    0x3E, 0x8E, 0xED, 0x44, // 014F: MOV E,A ; MVI C,2 ; CALL 5 -> print 'r'
    0x5F, 0x0E, 0x02, 0xCD, 0x05, 0x00, // 0155: MVI C,0 ; CALL 5 -> halt
    0x0E, 0x00, 0xCD, 0x05, 0x00, // 015A SRC:  "LDIR OK$"
    b'L', b'D', b'I', b'R', b' ', b'O', b'K', b'$',
    // 0162 BUF:  16 zero bytes (LDIR destination)
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    // 0172 MSG2: "EXX WORKS$"
    b'E', b'X', b'X', b' ', b'W', b'O', b'R', b'K', b'S', b'$', // 017C RLDVAL: 12H
    0x12,
];

/// The exact BDOS text correct execution prints (see the module comment).
const EXPECTED: &[u8] = b"Y.....LDIR OKEXX WORKS2r";

#[test]
fn z80_mini_prints_exact_expected_text() {
    let mut cpu = Cpu::with_kind(CpuKind::Z80);
    let mut bus = CpmBus::default();
    bus.load(PROG);
    run_cpm(&mut cpu, &mut bus);
    assert!(bus.halted, "the program never reached BDOS fn 0");
    assert_eq!(
        bus.out,
        EXPECTED,
        "BDOS text differs (got {:?})",
        String::from_utf8_lossy(&bus.out)
    );
}
