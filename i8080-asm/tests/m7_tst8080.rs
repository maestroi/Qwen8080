//! M7 ground truth: the assembler must reproduce TST8080's machine code.
//!
//! Two layers of evidence, both from the reference (never from this
//! project's own output):
//!
//! 1. Snippet tests with expected bytes taken from TST8080.PRN / the
//!    Intel 8080 opcode map (documented values, no fixtures needed).
//! 2. The full TST8080.ASM → bytes compare against the reference
//!    TST8080.COM (zero-padded to whole 128-byte records, per GOAL.md)
//!    and a per-line spot-check against TST8080.PRN. Skipped when the
//!    fixtures have not been fetched, so a fresh clone stays green.

use i8080_asm::assemble;
use std::path::PathBuf;

fn fixture(name: &str) -> Option<PathBuf> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("fixtures")
        .join(name);
    path.is_file().then_some(path)
}

/// Assemble `src` at 0100h, asserting success.
fn ok(src: &str) -> Vec<u8> {
    match assemble(src, 0x0100) {
        Ok(bytes) => bytes,
        Err(e) => panic!("assemble failed at line {}: {}", e.line, e.msg),
    }
}

// ---- Snippet tests: expected bytes are documented 8080 encodings,
// each opcode verified against TST8080.PRN (the reference listing).

#[test]
fn data_transfer_group() {
    // MVI A,imm = 3E dd (PRN: `0152 3E77 MVI A,077H`... and every MVI A
    // line in the listing); MOV r,r' = 40 + 8*dst + src (PRN: MOV B,A =
    // 47, MOV A,M = 7E, MOV M,B = 70); LXI rp,word = 01 + 16*rp (PRN:
    // LXI SP = 31, LXI H = 21); STA/LDA/SHLD/LHLD = 32/3A/22/2A (PRN
    // lines `STA TEMP0`, `LDA TEMPP+1`, `SHLD SAVSTK`, `LHLD TEMPP`);
    // LDAX/STAX B/D = 0A/1A and 02/12 (PRN: LDAX B = 0A, STAX D = 12);
    // XCHG = EB (PRN).
    let src = "\
        MVI A,077H
        MOV B,A
        MOV A,M
        MOV M,B
        LXI H,1234H
        LXI SP,TEMP
        LDA TEMP
        STA TEMP
        LHLD TEMP
        SHLD TEMP
        LDAX B
        LDAX D
        STAX B
        STAX D
        XCHG
        TEMP: NOP
    ";
    assert_eq!(
        ok(src),
        vec![
            0x3E, 0x77, // MVI A,077H
            0x47, // MOV B,A
            0x7E, // MOV A,M
            0x70, // MOV M,B
            0x21, 0x34, 0x12, // LXI H,1234H
            0x31, 0x1C, 0x01, // LXI SP,TEMP (TEMP = 011Ch)
            0x3A, 0x1C, 0x01, // LDA TEMP
            0x32, 0x1C, 0x01, // STA TEMP
            0x2A, 0x1C, 0x01, // LHLD TEMP
            0x22, 0x1C, 0x01, // SHLD TEMP
            0x0A, // LDAX B
            0x1A, // LDAX D
            0x02, // STAX B
            0x12, // STAX D
            0xEB, // XCHG
            0x00, // NOP (TEMP)
        ]
    );
}

#[test]
fn arithmetic_logic_group() {
    // ADD/ADC/SUB/SBB/ANA/XRA/ORA/CMP r = 80h/88h/90h/98h/A0h/A8h/B0h/
    // B8h + r (PRN: ADD B = 80, CMP M = BE, ...); immediates ADI/ACI/
    // SUI/SBI/ANI/XRI/ORI/CPI = C6/CE/D6/DE/E6/EE/F6/FE dd (PRN lines
    // for every one); INR/DCR r = 04h/05h + 8*r (PRN: INR C = 0C, DCR
    // M = 35, INR A = 3C); DAA/CMA/STC/CMC = 27/2F/37/3F (PRN).
    let src = "\
        ADD B
        ADC M
        SUB L
        SBB A
        ANA H
        XRA L
        ORA M
        CMP A
        ADI 00AH
        ACI 00AH
        SUI 00CH
        SBI 0F1H
        ANI 055H
        XRI 00FH
        ORI 03AH
        CPI 047H
        INR C
        DCR M
        INR A
        DAA
        CMA
        STC
        CMC
    ";
    assert_eq!(
        ok(src),
        vec![
            0x80, 0x8E, 0x95, 0x9F, 0xA4, 0xAD, 0xB6, 0xBF, // ADD B..CMP A
            0xC6, 0x0A, 0xCE, 0x0A, 0xD6, 0x0C, 0xDE, 0xF1, // immediates
            0xE6, 0x55, 0xEE, 0x0F, 0xF6, 0x3A, 0xFE, 0x47, 0x0C, 0x35,
            0x3C, // INR C, DCR M, INR A
            0x27, 0x2F, 0x37, 0x3F, // DAA CMA STC CMC
        ]
    );
}

#[test]
fn branch_call_stack_group() {
    // JMP/Jcc = C3/CA/C2/DA/D2/E2/EA/F2/FA (PRN: JMP = C3, JZ = CA,
    // JC = DA, JM = FA, ...); CALL/Ccc = CD/CC/C4/D4/DC/E4/EC/F4/FC
    // (PRN); RET/Rcc = C9/C8/C0/D8/D0/E0/E8/F0/F8 (PRN); PUSH/POP =
    // C5h/D5h/E5h/F5h and C1h/D1h/E1h/F1h (PRN: PUSH PSW = F5, POP B =
    // C1); INX/DCX/DAD = 03h/0Bh/09h + 16*rp (PRN: INX SP = 33, DCX B =
    // 0B, DAD SP = 39); XTHL/SPHL/PCHL = E3/F9/E9 (PRN); RLC/RRC/RAL/
    // RAR = 07/0F/17/1F (PRN).
    let src = "\
        JMP TARG
        JZ TARG
        JNZ TARG
        JC TARG
        JNC TARG
        JPO TARG
        JPE TARG
        JP TARG
        JM TARG
        CALL TARG
        CZ TARG
        CNZ TARG
        CC TARG
        CNC TARG
        CPO TARG
        CPE TARG
        CP TARG
        CM TARG
        RET
        RZ
        RNZ
        RC
        RNC
        RPO
        RPE
        RP
        RM
        PUSH B
        PUSH D
        PUSH H
        PUSH PSW
        POP B
        POP D
        POP H
        POP PSW
        INX B
        INX D
        INX H
        INX SP
        DCX B
        DCX D
        DCX H
        DCX SP
        DAD B
        DAD D
        DAD H
        DAD SP
        XTHL
        SPHL
        PCHL
        RLC
        RRC
        RAL
        RAR
        TARG: NOP
    ";
    // Layout from 0100h: 9 Jcc/JMP x3 = 27, 9 CALL/Ccc x3 = 27, 9
    // RET/Rcc x1 = 9, 4 PUSH + 4 POP = 8, 4 INX + 4 DCX + 4 DAD = 12,
    // XTHL/SPHL/PCHL = 3, 4 rotates = 4 -> TARG (the NOP) lands at
    // offset 90 = 015Ah, so every branch operand is 5A 01.
    let expect: Vec<u8> = vec![
        0xC3, 0x5A, 0x01, // JMP TARG
        0xCA, 0x5A, 0x01, 0xC2, 0x5A, 0x01, 0xDA, 0x5A, 0x01, 0xD2, 0x5A, 0x01, //
        0xE2, 0x5A, 0x01, 0xEA, 0x5A, 0x01, 0xF2, 0x5A, 0x01, 0xFA, 0x5A, 0x01, //
        0xCD, 0x5A, 0x01, 0xCC, 0x5A, 0x01, 0xC4, 0x5A, 0x01, 0xDC, 0x5A, 0x01, //
        0xD4, 0x5A, 0x01, 0xE4, 0x5A, 0x01, 0xEC, 0x5A, 0x01, 0xF4, 0x5A, 0x01, //
        0xFC, 0x5A, 0x01, //
        0xC9, 0xC8, 0xC0, 0xD8, 0xD0, 0xE0, 0xE8, 0xF0, 0xF8, // RET..RM
        0xC5, 0xD5, 0xE5, 0xF5, // PUSH B D H PSW
        0xC1, 0xD1, 0xE1, 0xF1, // POP  B D H PSW
        0x03, 0x13, 0x23, 0x33, // INX B D H SP
        0x0B, 0x1B, 0x2B, 0x3B, // DCX B D H SP
        0x09, 0x19, 0x29, 0x39, // DAD B D H SP
        0xE3, 0xF9, 0xE9, // XTHL SPHL PCHL
        0x07, 0x0F, 0x17, 0x1F, // RLC RRC RAL RAR
        0x00, // TARG: NOP
    ];
    assert_eq!(ok(src), expect);
}

#[test]
fn directives_org_equ_db_dw_ds() {
    // ORG sets the location counter; EQU defines a value symbol (with an
    // expression, like TST8080's `STACK EQU TEMPP+256`); DB emits bytes
    // (numbers and quoted strings); DW emits low-then-high (PRN:
    // `06BD BF06 TEMPP: DW TEMP0` with TEMP0 = 06BFh); DS reserves
    // zeroed space (PRN: `06BF TEMP0: DS 1` emits nothing but advances).
    let src = "\
        ORG 100H
        TOP: DW BOT
        DS 1
        BOT: DS 2
        MSG: DB 'AB',13,10,'$'
        OFF: EQU TOP+256
        MVI A,(OFF / 0FFH)
        MVI H,(OFF AND 0FFH)
        END
    ";
    // Layout: TOP = 0100, DW BOT emits BOT's address — BOT lands after
    // `DS 1`, at 0103, so the word is 03 01 (low first). DS 1 -> byte at
    // 0102, DS 2 -> 0103-0104 (zero-filled, part of the image).
    // MSG = 0105: 'AB' = 41 42, 13 = 0D, 10 = 0A, '$' = 24 -> 0109.
    // OFF = TOP+256 = 0200. OFF/0FFH = 512/255 = 2, OFF AND 0FFH = 0.
    // MVI A at 010A, MVI H at 010C -> image spans 0100..010D (14 bytes).
    assert_eq!(
        ok(src),
        vec![
            0x03, 0x01, // DW BOT (BOT = 0103h, low byte first)
            0x00, // DS 1 (zero-filled space is part of the image)
            0x00, 0x00, // DS 2 (BOT)
            0x41, 0x42, 0x0D, 0x0A, 0x24, // DB 'AB',13,10,'$'
            0x3E, 0x02, // MVI A,(OFF / 0FFH) = 2
            0x26, 0x00, // MVI H,(OFF AND 0FFH) = 0
        ]
    );
    let bytes = ok(src);
    assert_eq!(bytes.len(), 0x010D - 0x0100 + 1, "image must span ORG..END");
    assert_eq!(&bytes[3..5], &[0x00, 0x00], "DS 2 reserves two zero bytes");
}

#[test]
fn labels_with_and_without_colons() {
    // TST8080.ASM uses both forms: `CPU:` and `WELCOM DB ...` /
    // `TEMP2 DS 1` (no colon). Both must define the label.
    let src = "\
        ORG 100H
        L1: JMP L2
        L2  NOP
        JMP L1
    ";
    // L1 = 0100h, L2 = 0103h: JMP L2 = C3 03 01, NOP = 00,
    // JMP L1 = C3 00 01.
    assert_eq!(ok(src), vec![0xC3, 0x03, 0x01, 0x00, 0xC3, 0x00, 0x01]);
}

// ---- Full-file compare against the reference (skips without fixtures).

#[test]
fn tst8080_asm_matches_tst8080_com_and_prn() {
    let (Some(asm), Some(com), Some(prn)) = (
        fixture("TST8080.ASM"),
        fixture("TST8080.COM"),
        fixture("TST8080.PRN"),
    ) else {
        eprintln!("fixtures not fetched — skipping");
        return;
    };
    let src = std::fs::read_to_string(&asm).expect("read TST8080.ASM");
    let bytes = assemble(&src, 0x0100).expect("TST8080.ASM must assemble");

    // GOAL.md: the program occupies 0100h-06C5h (1478 bytes); the .COM is
    // zero-padded to whole 128-byte records, so pad the same way.
    assert_eq!(bytes.len(), 1478, "program must span 0100h-06C5h");
    let padded_len = (128 - (bytes.len() % 128)) % 128;
    let mut padded = bytes.clone();
    padded.extend(std::iter::repeat_n(0, padded_len));
    let com = std::fs::read(&com).expect("read TST8080.COM");
    assert_eq!(
        padded, com,
        "zero-padded output must equal TST8080.COM byte for byte"
    );

    // Per-line spot-check: every listing line "ADDR B1B2.." must match
    // out at ADDR-0100h (the same comparison checks/m07.sh makes).
    let mut checked = 0usize;
    for line in std::fs::read_to_string(&prn)
        .expect("read TST8080.PRN")
        .lines()
    {
        let Some(rest) = line.strip_prefix(' ') else {
            continue;
        };
        let mut it = rest.split_whitespace();
        let (Some(addr_s), Some(hex_s)) = (it.next(), it.next()) else {
            continue;
        };
        if addr_s.len() != 4
            || !addr_s.chars().all(|c| c.is_ascii_hexdigit())
            || hex_s.len() % 2 != 0
            || !hex_s.chars().all(|c| c.is_ascii_hexdigit())
        {
            continue;
        }
        let addr = u32::from_str_radix(addr_s, 16).unwrap();
        let bts = hex::decode(hex_s);
        let off = addr as usize - 0x0100;
        assert!(
            off + bts.len() <= bytes.len(),
            "PRN {addr_s} outside program range"
        );
        assert_eq!(
            &bytes[off..off + bts.len()],
            bts.as_slice(),
            "PRN line {addr_s} {hex_s} mismatch"
        );
        checked += 1;
    }
    assert!(
        checked > 400,
        "expected hundreds of listing lines, checked {checked}"
    );
}

/// Minimal hex decoder (no external crates allowed).
mod hex {
    pub fn decode(s: &str) -> Vec<u8> {
        s.as_bytes()
            .chunks(2)
            .map(|pair| {
                let h = (pair[0] as char).to_digit(16).unwrap() as u8;
                let l = (pair[1] as char).to_digit(16).unwrap() as u8;
                h << 4 | l
            })
            .collect()
    }
}
