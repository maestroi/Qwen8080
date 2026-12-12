//! Skeleton tests: the assembler's public API exists and behaves. M1 stood
//! up the API (only empty programs assembled); M7 made it real, so these
//! now check a valid program assembles to its bytes and a bad one reports
//! the line and the problem.

use i8080_asm::assemble;

#[test]
fn empty_source_assembles_to_no_bytes() {
    assert_eq!(assemble("", 0x0100), Ok(Vec::new()));
    assert_eq!(assemble("   \n\t", 0x0100), Ok(Vec::new()));
}

#[test]
fn valid_source_assembles_and_undefined_symbol_reports_line() {
    // M7 made the assembler real: a valid program assembles to its bytes
    // (MVI A,0FFH = 3E FF, the encoding TST8080.PRN shows for every
    // `MVI A,dd`).
    assert_eq!(assemble("MVI A, 0FFH", 0x0100), Ok(vec![0x3E, 0xFF]));
    // A source referencing an undefined symbol reports the line and the
    // problem (M8 refines the CLI's one-line wording; the error itself
    // carries line + message).
    let err = assemble("LXI H, NOPE\n", 0x0100).unwrap_err();
    assert_eq!(err.line, 1);
    assert!(!err.msg.is_empty());
}
