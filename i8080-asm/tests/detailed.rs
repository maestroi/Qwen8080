use i8080_asm::{assemble, assemble_detailed};

#[test]
fn detailed_assembly_includes_symbols_map_and_columns() {
    let src = "ORG 0100H\nSTART: MVI C,9\nLXI D,MSG\nCALL 5\nRET\nMSG: DB 'HI$'\n";
    let a = assemble_detailed(src, 0x100).unwrap();
    assert_eq!(a.bytes, assemble(src, 0x100).unwrap());
    assert_eq!(a.symbols.get("START"), Some(&0x0100));
    assert_eq!(a.symbols.get("MSG"), Some(&0x0109));
    assert_eq!(a.source_map[0].address, 0x0100);
    assert_eq!(a.source_map[0].line, 2);
    assert!(a.source_map[0].column >= 1);
    assert!(a.source_map.iter().any(|e| e.line == 6 && e.length == 3));
}

#[test]
fn operand_errors_carry_a_source_column() {
    let err = assemble_detailed("ORG 0100H\n\tMVI B, 12G\n", 0x100).unwrap_err();
    assert_eq!(err.line, 2);
    assert!(err.column >= 1);
    assert!(err.msg.to_ascii_lowercase().contains("number"));
}
