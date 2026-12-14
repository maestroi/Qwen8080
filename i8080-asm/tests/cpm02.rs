//! M2 ground truth: the assembler reads Digital Research source as written.
//!
//! Syntax beyond TST8080's: `!` statement separators, IF/ELSE/ENDIF over
//! true/false equates, the DR expression operators NOT/AND/OR/SHL/SHR/MOD,
//! `$` (the location counter), TITLE, a label alone on a line followed
//! only by a comment, upper or lower case, and a source ending at the
//! first Ctrl-Z. Expected bytes are the documented 8080 encodings (the
//! same table `opcode.rs` was checked against via TST8080.PRN) and the
//! semantics read from the DRI assembler's own source (AS5OPER.ASM /
//! AS6MAIN.ASM in cpm2-plm.zip: NOT/SHL/SHR are 16-bit, IF is true when
//! the expression's LSB is set, `$` is the program counter, TITLE is
//! listing-only). The full-file compares skip without fixtures.

use i8080_asm::assemble;
use std::path::PathBuf;

fn fixture(rel: &str) -> Option<PathBuf> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("fixtures")
        .join(rel);
    path.is_file().then_some(path)
}

/// Assemble at 0100h, asserting success.
fn ok(src: &str) -> Vec<u8> {
    match assemble(src, 0x0100) {
        Ok(bytes) => bytes,
        Err(e) => panic!("assemble failed at line {}: {}", e.line, e.msg),
    }
}

/// Assemble at 0100h, asserting it fails naming `needle` in the message.
fn bad(src: &str, needle: &str) {
    match assemble(src, 0x0100) {
        Ok(bytes) => panic!("expected an error, got {} byte(s)", bytes.len()),
        Err(e) => assert!(
            e.msg.contains(needle),
            "error message {:?} does not mention {needle:?}",
            e.msg
        ),
    }
}

// ---- `!` statement separators (DUMP.ASM line 101: `PUSH H! PUSH D! PUSH B`).

#[test]
fn bang_separates_statements() {
    // PUSH rp = C5h + 16*rp: B->C5, D->D5, H->E5 (opcode.rs, checked via
    // TST8080.PRN); DUMP's BREAK routine pushes H, D, B in that order.
    assert_eq!(
        ok("ORG 0100H\nPUSH H! PUSH D! PUSH B"),
        vec![0xE5, 0xD5, 0xC5]
    );
    // The inverse pops B, D, H (DUMP line 104).
    assert_eq!(ok("POP B! POP D! POP H"), vec![0xC1, 0xD1, 0xE1]);
}

#[test]
fn bang_inside_comment_does_not_split() {
    // A `!` inside a `;` comment is text, not a separator.
    assert_eq!(ok("PUSH B; push B! not a separator"), vec![0xC5]);
    // And not inside a DB string either.
    assert_eq!(ok("DB 'A!B'"), vec![b'A', b'!', b'B']);
}

// ---- IF / ELSE / ENDIF over true/false equates.

#[test]
fn if_else_endif() {
    let src = "\
        ORG 0100H
        TRUE EQU 1
        FALSE EQU 0
        IF TRUE
        NOP
        ELSE
        HLT
        ENDIF
        ";
    // True branch taken: NOP = 00, the HLT else-branch skipped.
    assert_eq!(ok(src), vec![0x00]);
    let src = src.replace("IF TRUE", "IF FALSE");
    // False branch: NOP skipped, HLT = 76 emitted.
    assert_eq!(ok(&src), vec![0x76]);
}

#[test]
fn if_nested_in_false_branch() {
    let src = "\
        ORG 0100H
        IF 0
        IF 1
        NOP
        ENDIF
        ELSE
        HLT
        ENDIF
        ";
    // The whole outer-false region (nested IF included) is skipped.
    assert_eq!(ok(src), vec![0x76]);
}

#[test]
fn if_true_is_lsb_set() {
    // AS6MAIN.ASM SIF: `MOV A,L / RAR / JC` — true iff the expression's
    // LSB is 1, so 1 and 3 are true, 0 and 2 are false.
    assert_eq!(ok("IF 3\nNOP\nENDIF"), vec![0x00]);
    assert_eq!(ok("IF 1\nNOP\nENDIF"), vec![0x00]);
    assert_eq!(ok("IF 2\nNOP\nENDIF"), Vec::<u8>::new());
    assert_eq!(ok("IF 0\nNOP\nENDIF"), Vec::<u8>::new());
}

#[test]
fn unbalanced_conditional_is_an_error() {
    bad("IF 1\nNOP", "ENDIF");
    bad("ENDIF", "ENDIF");
}

// ---- DR expression operators: NOT, AND, OR, SHL, SHR, MOD (16-bit per
// AS5OPER's EXP16 evaluation; SHL/SHR counts 0-16 per SHFT).

#[test]
fn dr_operators() {
    // NOT is the 16-bit complement; DB emits one byte per numeric item
    // (the low byte), DW two (low then high) — the documented encodings.
    assert_eq!(ok("DB NOT 0"), vec![0xFF]);
    assert_eq!(ok("DW NOT 0"), vec![0xFF, 0xFF]);
    assert_eq!(ok("DB NOT 0FFFFH"), vec![0x00]);
    assert_eq!(ok("DB 0F0H AND 0FFH"), vec![0xF0]);
    assert_eq!(ok("DB 0F0H OR 0FH"), vec![0xFF]);
    assert_eq!(ok("DB 0FFH XOR 0FH"), vec![0xF0]);
    assert_eq!(ok("DB 1H SHL 4"), vec![0x10]);
    assert_eq!(ok("DB 0FFH SHR 4"), vec![0x0F]);
    assert_eq!(ok("DB 8000H SHR 16"), vec![0x00]);
    assert_eq!(ok("DB 10 MOD 3"), vec![0x01]);
    // Lower case operators work the same.
    assert_eq!(ok("DB 1h shl 4"), vec![0x10]);
}

#[test]
fn shl_count_over_16_is_an_error() {
    // AS5OPER SHFT rejects counts above 16.
    bad("DB 1H SHL 17", "shift");
}

// ---- `$` is the location counter (AS4SEAR: `($-CINX)/2-1`,
// `($ AND 0FFE0H) + 20H`).

#[test]
fn dollar_is_location_counter() {
    // At the DB the location counter is 0101 (one NOP at 0100).
    assert_eq!(ok("ORG 0100H\nNOP\nDB $-0100H"), vec![0x00, 0x01]);
    // In an EQU, `$` is the counter at the EQU's own line.
    assert_eq!(
        ok("ORG 0100H\nNOP\nEQUVAL EQU $\nDB EQUVAL-0100H"),
        vec![0x00, 0x01]
    );
    // Masked form from the DRI source itself: at the ENDMOD line `$` is
    // 0101, so ENDMOD = (0101 AND FFE0) + 20 = 0120, minus 0100 = 0x20.
    assert_eq!(
        ok("ORG 0100H\nNOP\nENDMOD EQU ($ AND 0FFE0H) + 20H\nDB ENDMOD-0100H"),
        vec![0x00, 0x20]
    );
}

// ---- Character literals in expressions (DUMP line 128 `ADI '0'`,
// line 132 `ADI 'A' - 10`).

#[test]
fn char_literals_in_expressions() {
    // '0' = 030H, 'A' = 041H (ASCII): ADI imm = C6 dd.
    assert_eq!(ok("ADI '0'"), vec![0xC6, 0x30]);
    assert_eq!(ok("ADI 'A' - 10"), vec![0xC6, 0x37]);
    assert_eq!(ok("MVI A,'Z'"), vec![0x3E, 0x5A]);
}

// ---- TITLE is listing-only (every DRI module source starts with it).

#[test]
fn title_emits_nothing() {
    assert_eq!(ok("TITLE 'DUMP'\nORG 0100H\nNOP"), vec![0x00]);
}

// ---- A label alone on a line, followed only by a comment (DUMP line 50
// `OPENOK:` + comment, line 212 `STKTOP:`).

#[test]
fn label_alone_with_only_a_comment() {
    let src = "\
        ORG 0100H
        OPENOK:\t; comment only
        NOP
        LDA OPENOK
        ";
    // LDA addr = 3A lo hi; OPENOK is 0100.
    assert_eq!(ok(src), vec![0x00, 0x3A, 0x00, 0x01]);
    // The bare (no-colon) form defines the label too: L2 is 0100 (the
    // label's own line, before the NOP).
    assert_eq!(ok("L2\nNOP\nLDA L2"), vec![0x00, 0x3A, 0x00, 0x01]);
}

// ---- Upper or lower case (DRI source is case-insensitive throughout).

#[test]
fn case_insensitive() {
    // MOV B,A = 47, LXI H,imm = 21 lo hi (documented encodings).
    assert_eq!(
        ok("org 0100h\nmov b,a\nlxi h,100h\nend"),
        vec![0x47, 0x21, 0x00, 0x01]
    );
    // Lower-case symbols resolve to the same symbol.
    assert_eq!(ok("val equ 5\nmvi a,val"), vec![0x3E, 0x05]);
    // ... but DB string text keeps its case.
    assert_eq!(ok("DB 'aB'"), vec![b'a', b'B']);
}

// ---- A text file ends at the first Ctrl-Z.

#[test]
fn source_ends_at_first_ctrl_z() {
    let src = "ORG 0100H\nMVI A,1H\n\u{1A}THIS GARBAGE WOULD NOT ASSEMBLE !!\n";
    assert_eq!(ok(src), vec![0x3E, 0x01]);
}

// ---- Full files against the references (skip without fixtures).

#[test]
fn dump_asm_matches_dump_com_prefix() {
    // The zip's DUMP.COM is internally inconsistent: its bytes 276..512
    // (file offset 0x113, starting with EA — an undefined 8080 opcode —
    // and referencing TPA addresses outside the file) are content no
    // assembly of DUMP.ASM can produce; that region is the source's
    // IBP/OLDSP/DS 64, which DS must fill with zeros (PLAN M2 ruling,
    // NOTES.md 2026-12-13). The reachable ground truth: the first 275
    // bytes — every instruction + both messages, layout forced by
    // DUMP.COM's own STA/LDA IBP=0213, SHLD OLDSP=0215 and LXI
    // SP,STKTOP=0257 encodings — plus the source-determined length
    // (275 + DS 68 = 343) and the DS region's zeros; checks/cpm02.sh
    // asserts the same against the zip's own files.
    let (Some(asm), Some(com)) = (fixture("cpm2-plm/DUMP.ASM"), fixture("cpm2-plm/DUMP.COM"))
    else {
        eprintln!("fixtures not fetched — skipping");
        return;
    };
    let src = std::fs::read_to_string(&asm).expect("read DUMP.ASM");
    let bytes = assemble(&src, 0x0100).expect("DUMP.ASM must assemble");
    let com = std::fs::read(&com).expect("read DUMP.COM");
    let verified = 275;
    assert!(
        bytes.len() >= verified,
        "output {} bytes shorter than the verified prefix {}",
        bytes.len(),
        verified
    );
    assert_eq!(
        &bytes[..verified],
        &com[..verified],
        "bytes differ from DUMP.COM over the verified prefix"
    );
    assert_eq!(
        bytes.len(),
        343,
        "output {} bytes, want 343 (code+messages 275 + DS 68, STKTOP=0257)",
        bytes.len()
    );
    assert!(
        bytes[verified..].iter().all(|&b| b == 0),
        "DS region (bytes {}..) is not zeros",
        verified
    );
}

#[test]
fn tst8080_asm_still_matches_tst8080_com() {
    let (Some(asm), Some(com)) = (fixture("TST8080.ASM"), fixture("TST8080.COM")) else {
        eprintln!("fixtures not fetched — skipping");
        return;
    };
    let src = std::fs::read_to_string(&asm).expect("read TST8080.ASM");
    let bytes = assemble(&src, 0x0100).expect("TST8080.ASM must assemble");
    let com = std::fs::read(&com).expect("read TST8080.COM");
    assert!(bytes.len() <= com.len());
    assert_eq!(&bytes[..], &com[..bytes.len()]);
}
