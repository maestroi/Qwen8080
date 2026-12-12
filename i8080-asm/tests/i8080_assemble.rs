use i8080_asm::assemble;

/// Empty source must fail cleanly: an error naming a line and a reason,
/// never Ok and never a panic.
#[test]
fn empty_source_is_a_clean_error() {
    let r = assemble("");
    assert!(r.is_err(), "empty source must error, got Ok: {r:?}");
    let e = r.unwrap_err();
    assert!(e.line >= 1, "error must name a line, got {}", e.line);
    assert!(!e.msg.is_empty(), "error must carry a reason");
}
