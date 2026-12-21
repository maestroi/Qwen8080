use std::process::Command;
use z80_asm::{assemble, assemble_detailed};

#[test]
fn directives_symbols_and_source_map() {
    let src =
        "BDOS EQU 5\nORG 0x100\nSTART: LD C,9\nLD DE,MSG\nCALL BDOS\nHALT\nMSG: DB 'HI$'\nEND\n";
    let a = assemble_detailed(src, 0x100).unwrap();
    assert_eq!(a.bytes[0..2], [0x0E, 0x09]);
    assert_eq!(a.bytes[2..5], [0x11, 0x09, 0x01]);
    assert_eq!(a.symbols.get("START"), Some(&0x100));
    assert_eq!(a.symbols.get("MSG"), Some(&0x109));
    assert!(a.source_map.iter().any(|e| e.line == 3));
    assert_eq!(assemble(src, 0x100).unwrap(), a.bytes);
}

#[test]
fn error_has_line_and_column() {
    let err = assemble("ORG 0x100\nLD B, 999\n", 0x100).unwrap_err();
    assert_eq!(err.line, 2);
    assert!(err.column >= 1);
}

#[test]
fn cli_writes_binary_and_map() {
    let dir = std::env::temp_dir().join(format!("z80-asm-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let src = dir.join("main.asm");
    let bin = dir.join("main.bin");
    let map = dir.join("main.map.json");
    std::fs::write(&src, "ORG 0x100\nLD A, 0x42\nRET\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_z80-asm"))
        .args([
            src.to_str().unwrap(),
            "-o",
            bin.to_str().unwrap(),
            "--map",
            map.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(std::fs::read(bin).unwrap(), [0x3E, 0x42, 0xC9]);
    assert!(std::fs::read_to_string(map).unwrap().contains("main.asm"));
    let _ = std::fs::remove_dir_all(&dir);
}

fn enc(src: &str) -> Vec<u8> {
    z80_asm::assemble(src, 0x100).unwrap()
}

#[test]
fn encodes_z80_instruction_families() {
    // 8-bit loads, immediate and indirect
    assert_eq!(enc("LD A,0x42"), [0x3E, 0x42]);
    assert_eq!(enc("LD A,(HL)"), [0x7E]);
    assert_eq!(enc("LD (HL),B"), [0x70]);
    assert_eq!(enc("LD (0x1234),A"), [0x32, 0x34, 0x12]);
    assert_eq!(enc("LD A,(0x1234)"), [0x3A, 0x34, 0x12]);
    assert_eq!(enc("LD (BC),A"), [0x02]);
    assert_eq!(enc("LD A,(DE)"), [0x1A]);

    // indexed addressing
    assert_eq!(enc("LD IX,0x1234"), [0xDD, 0x21, 0x34, 0x12]);
    assert_eq!(enc("LD A,(IX+2)"), [0xDD, 0x7E, 0x02]);
    assert_eq!(enc("LD (IY-1),B"), [0xFD, 0x70, 0xFF]);

    // 16-bit loads and stores
    assert_eq!(enc("LD HL,0x1234"), [0x21, 0x34, 0x12]);
    assert_eq!(enc("LD DE,(0x2000)"), [0xED, 0x5B, 0x00, 0x20]);
    assert_eq!(enc("PUSH AF"), [0xF5]);
    assert_eq!(enc("POP IY"), [0xFD, 0xE1]);

    // ALU and arithmetic
    assert_eq!(enc("ADD A,B"), [0x80]);
    assert_eq!(enc("ADC A,0x12"), [0xCE, 0x12]);
    assert_eq!(enc("SUB (HL)"), [0x96]);
    assert_eq!(enc("SBC A,C"), [0x99]);
    assert_eq!(enc("AND 0x0F"), [0xE6, 0x0F]);
    assert_eq!(enc("XOR D"), [0xAA]);
    assert_eq!(enc("OR E"), [0xB3]);
    assert_eq!(enc("CP H"), [0xBC]);
    assert_eq!(enc("INC (IX+1)"), [0xDD, 0x34, 0x01]);
    assert_eq!(enc("DEC IY"), [0xFD, 0x2B]);
    assert_eq!(enc("ADD HL,DE"), [0x19]);
    assert_eq!(enc("ADC HL,BC"), [0xED, 0x4A]);
    assert_eq!(enc("SBC HL,SP"), [0xED, 0x72]);
    assert_eq!(enc("ADD IX,IX"), [0xDD, 0x29]);

    // control flow and stack
    assert_eq!(enc("JP 0x1234"), [0xC3, 0x34, 0x12]);
    assert_eq!(enc("JP NZ,0x1234"), [0xC2, 0x34, 0x12]);
    assert_eq!(enc("JP (HL)"), [0xE9]);
    assert_eq!(enc("JR -2"), [0x18, 0xFE]);
    assert_eq!(enc("JR C,0x110"), [0x38, 0x0E]);
    assert_eq!(enc("DJNZ 0x100"), [0x10, 0xFE]);
    assert_eq!(enc("CALL 0x1234"), [0xCD, 0x34, 0x12]);
    assert_eq!(enc("RET Z"), [0xC8]);
    assert_eq!(enc("RST 0x38"), [0xFF]);

    // CB, ED and exchange/bit families
    assert_eq!(enc("BIT 3,A"), [0xCB, 0x5F]);
    assert_eq!(enc("SET 7,(HL)"), [0xCB, 0xFE]);
    assert_eq!(enc("RES 1,(IX+2)"), [0xDD, 0xCB, 0x02, 0x8E]);
    assert_eq!(enc("RLC B"), [0xCB, 0x00]);
    assert_eq!(enc("SLL A"), [0xCB, 0x37]);
    assert_eq!(enc("SRL (IY+0)"), [0xFD, 0xCB, 0x00, 0x3E]);
    assert_eq!(enc("RLD"), [0xED, 0x6F]);
    assert_eq!(enc("LDI"), [0xED, 0xA0]);
    assert_eq!(enc("LDIR"), [0xED, 0xB0]);
    assert_eq!(enc("CPIR"), [0xED, 0xB1]);
    assert_eq!(enc("IN A,(0xFE)"), [0xDB, 0xFE]);
    assert_eq!(enc("OUT (0xFE),A"), [0xD3, 0xFE]);
    assert_eq!(enc("IN A,(C)"), [0xED, 0x78]);
    assert_eq!(enc("OUT (C),B"), [0xED, 0x41]);
    assert_eq!(enc("IM 1"), [0xED, 0x56]);
    assert_eq!(enc("EX AF,AF'"), [0x08]);
    assert_eq!(enc("EXX"), [0xD9]);
    assert_eq!(enc("EI"), [0xFB]);
    assert_eq!(enc("DI"), [0xF3]);
    assert_eq!(enc("HALT"), [0x76]);
    assert_eq!(enc("NOP"), [0x00]);
}

#[test]
fn rejects_bad_operands_with_location() {
    let err = z80_asm::assemble("ORG 0x100\nLD A,(IX+200)\n", 0x100).unwrap_err();
    assert_eq!(err.line, 2);
    assert!(err.column >= 1);
    assert!(z80_asm::assemble("ORG 0x100\nJR 0x200\n", 0x100).is_err());
}
