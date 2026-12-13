//! M9 prerequisite: the game reads its input ports, so the assembler must
//! encode `IN port` and `OUT port`.
//!
//! Ground truth (not this project's own output): the reference opcode
//! table `.git/openloop-ref/8080a-table.html` documents
//! `IN port  = 11011011 (DBh)` and `OUT port = 11010011 (D3h)`, both
//! 10 T-states, port carried in the second byte — the same Intel 8080
//! encoding the Intel manual gives. The port operand is a byte immediate
//! (expression, label or literal).

use i8080_asm::assemble;

fn ok(src: &str) -> Vec<u8> {
    match assemble(src, 0x0000) {
        Ok(bytes) => bytes,
        Err(e) => panic!("assemble failed at line {}: {}", e.line, e.msg),
    }
}

#[test]
fn in_out_encode_db_d3() {
    // IN 1 -> DB 01, OUT 8 -> D3 08, HLT -> 76. Bytes from the reference
    // table above (11011011 / 11010011), port in the second byte.
    let src = "\
        IN 1
        OUT 8
        HLT
    ";
    assert_eq!(ok(src), vec![0xDB, 0x01, 0xD3, 0x08, 0x76]);
}

#[test]
fn port_operand_is_an_expression() {
    // The port may be a label/EQU expression, like every other operand.
    let src = "\
        P1PORT EQU 1
        IN P1PORT
        OUT P1PORT+7
    ";
    assert_eq!(ok(src), vec![0xDB, 0x01, 0xD3, 0x08]);
}

#[test]
fn port_must_fit_a_byte() {
    // A port number above 255 cannot be encoded — one-line error, not a
    // wrapped byte.
    match assemble("IN 256", 0x0000) {
        Ok(bytes) => panic!("IN 256 must not assemble, got {bytes:02X?}"),
        Err(e) => assert!(
            e.msg.contains("byte") || e.msg.contains("operand"),
            "error should name the byte-sized operand: {}",
            e.msg
        ),
    }
}
