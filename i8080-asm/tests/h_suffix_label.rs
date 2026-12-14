//! A label whose name ends in H with an all-hex prefix (`addh` in
//! OS2CCP.ASM) must resolve as the symbol, not as an Intel hex literal:
//! `call addh` has to target the label, not 0ADDh. The DRI operand scan
//! (AS4SEAR) looks the symbol table up before parsing numbers; the
//! tokenizer here parsed first, so the assembled CCP called into 0ADDh
//! (zero page) and CP/M's DIR/TYPE fell off into the NOP sled. Plain
//! hex literals must keep working.

use i8080_asm::assemble;

#[test]
fn h_suffix_label_beats_hex_literal() {
    let bytes = assemble(
        "ORG 0E400H\n\
         COMFCB\tEQU\t0EBBFH\n\
         FILL:\tLXI\tH,COMFCB\n\
         \tCALL\taddh\n\
         \tPUSH\tH\n\
         addh:\tADD\tL\n\
         \tMOV\tL,A\n\
         \tRNC\n\
         \tINR\tH\n\
         \tRET\n",
        0xE400,
    )
    .unwrap();
    // FILL: 21 BF EB (E400), CALL addh (E403) -> CD 07 E4, PUSH H (E406),
    // addh body at E407: 85 6F D0 24 C9.
    assert_eq!(
        bytes,
        vec![0x21, 0xBF, 0xEB, 0xCD, 0x07, 0xE4, 0xE5, 0x85, 0x6F, 0xD0, 0x24, 0xC9],
        "call addh must target the label, not 0ADDh"
    );
}

#[test]
fn plain_hex_literals_still_win_when_no_symbol() {
    assert_eq!(assemble("LXI H, 0ADDH", 0x0100), Ok(vec![0x21, 0xDD, 0x0A]));
    assert_eq!(assemble("MVI B, 0FFH", 0x0100), Ok(vec![0x06, 0xFF]));
}
