//! Bad-number error category (fix: `MVI B, 12G` used to be reported as
//! "undefined symbol '12G'", misleading a user who typed a number). The
//! token must be named as an invalid number, while genuine symbols keep
//! the symbol wording and valid literals keep working.

use i8080_asm::assemble;

#[test]
fn bad_number_named_as_invalid_number_with_line() {
    let err = assemble("ORG 0100h\n\tMVI B, 12G\n", 0x0100).unwrap_err();
    assert_eq!(err.line, 2, "error names the real line");
    assert!(
        err.msg.contains("12G"),
        "error names the token: {}",
        err.msg
    );
    assert!(
        err.msg.to_ascii_lowercase().contains("number"),
        "error names the category (number, not symbol): {}",
        err.msg
    );
}

#[test]
fn bad_number_on_first_line_also_works() {
    // `X: MVI B, 12G` (the M8 inline-check shape): same category.
    let err = assemble("X: MVI B, 12G", 0x0100).unwrap_err();
    assert_eq!(err.line, 1);
    assert!(
        err.msg.to_ascii_lowercase().contains("number"),
        "{}",
        err.msg
    );
    assert!(err.msg.contains("12G"), "{}", err.msg);
}

#[test]
fn undefined_symbol_keeps_symbol_wording() {
    let err = assemble("ORG 0100h\n\tJMP NO_SUCH\n", 0x0100).unwrap_err();
    assert_eq!(err.line, 2);
    assert!(err.msg.contains("NO_SUCH"), "{}", err.msg);
    assert!(
        err.msg.to_ascii_lowercase().contains("symbol"),
        "symbol errors must not become number errors: {}",
        err.msg
    );
}

#[test]
fn valid_number_literals_still_assemble() {
    assert_eq!(assemble("MVI B, 0FFH", 0x0100), Ok(vec![0x06, 0xFF]));
    assert_eq!(assemble("MVI B, 13", 0x0100), Ok(vec![0x06, 0x0D]));
    assert_eq!(assemble("MVI B, 101Q", 0x0100), Ok(vec![0x06, 0x41]));
    assert_eq!(assemble("MVI B, 1011B", 0x0100), Ok(vec![0x06, 0x0B]));
    // Identifiers that merely start with... no: symbols starting with a
    // letter are unaffected; `F0` stays a symbol even if undefined.
    let err = assemble("MVI B, F0H", 0x0100);
    assert!(err.is_ok(), "hex literal F0H still parses: {err:?}");
}
