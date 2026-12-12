//! M1 skeleton tests: the assembler's public API exists. The real two-pass
//! assembler lands in M7; until then only empty programs assemble.

use i8080_asm::{assemble, AsmError};

#[test]
fn empty_source_assembles_to_no_bytes() {
    assert_eq!(assemble("", 0x0100), Ok(Vec::new()));
    assert_eq!(assemble("   \n\t", 0x0100), Ok(Vec::new()));
}

#[test]
fn non_empty_source_reports_an_error_naming_line_and_problem() {
    let err: AsmError = assemble("MVI A, 0FFH", 0x0100).unwrap_err();
    assert_eq!(err.line, 1);
    assert!(!err.msg.is_empty());
}
