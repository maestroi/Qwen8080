//! Integration tests for i8080-asm's public API.
//!
//! Expected bytes use the documented 8080 encodings from the reference
//! material (8080a-table.html): MVI A,dd = 3E dd; MVI C,dd = 0E dd;
//! LXI D,dddd = 11 lo hi; CALL aaaa = CD lo hi; HLT = 76; RET = C9.
//! ASCII 'A'=41 'B'=42 'H'=48 'I'=49 CR=0D LF=0A '$'=24.

use i8080_asm::{assemble, AsmError};

#[test]
fn assembles_documented_subset_with_labels() {
    let src = "\
; comment line
        ORG     0100H
        MVI     A,0FFH
        LXI     D,MSG
        CALL    MSG
        HLT
MSG:    DB      'AB',0DH
";
    // 0100: 3E FF | 0102: 11 09 01 | 0105: CD 09 01 | 0108: 76 | 0109: 41 42 0D
    let want = vec![
        0x3E, 0xFF, 0x11, 0x09, 0x01, 0xCD, 0x09, 0x01, 0x76, 0x41, 0x42, 0x0D,
    ];
    assert_eq!(assemble(src).expect("must assemble"), want);
}

#[test]
fn equ_db_dw_ds_lay_out_the_image() {
    let src = "\
        ORG     0200H
N:      EQU     5
MSG:    DB      'HI',0DH,0AH,'$'
BUF:    DS      N
WORD:   DW      MSG
";
    // 0200: 48 49 0D 0A 24 | 0205: DS 5 (zeros) | 020A: DW 0200H -> 00 02
    let want = vec![
        0x48, 0x49, 0x0D, 0x0A, 0x24, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02,
    ];
    assert_eq!(assemble(src).expect("must assemble"), want);
}

#[test]
fn bad_line_reports_file_line_and_problem() {
    let src = "\
        ORG     0100H
        MVI     A,0FFH
        FROZNIC
";
    let err: AsmError = assemble(src).expect_err("must fail");
    assert_eq!(err.line, 3, "error must name the offending line");
    assert!(
        err.msg.to_uppercase().contains("FROZNIC"),
        "error must say what is wrong: {:?}",
        err.msg
    );
}