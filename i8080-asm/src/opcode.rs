//! 8080 instruction encoding (Intel mnemonics).
//!
//! Every opcode here was verified against the reference listing
//! TST8080.PRN (see `tests/m7_tst8080.rs`). The encodings are the
//! standard 8080 ones: INR/DCR r = 04h/05h + 8*r, MVI r,dd = 06h + 8*r,
//! MOV r1,r2 = 40h + 8*r1 + r2, LXI rp,dd = 01h + 16*rp, PUSH/POP =
//! C5h/C1h + 16*rp (PSW aliases rp 3), DAD/INX/DCX = 09h/03h/0Bh +
//! 16*rp, STAX/LDAX = 02h/0Ah + 16*rp.

/// 3-bit register code: B C D E H L M A.
fn reg(s: &str) -> Option<u8> {
    match s.to_ascii_uppercase().as_str() {
        "B" => Some(0),
        "C" => Some(1),
        "D" => Some(2),
        "E" => Some(3),
        "H" => Some(4),
        "L" => Some(5),
        "M" => Some(6),
        "A" => Some(7),
        _ => None,
    }
}

/// 2-bit register-pair code: B D H SP.
fn rp(s: &str) -> Option<u8> {
    match s.to_ascii_uppercase().as_str() {
        "B" => Some(0),
        "D" => Some(1),
        "H" => Some(2),
        "SP" => Some(3),
        _ => None,
    }
}

/// PUSH/POP pair code: B D H SP, with PSW accepted as an alias of SP.
fn rp_psw(s: &str) -> Option<u8> {
    match s.to_ascii_uppercase().as_str() {
        "PSW" => Some(3),
        other => rp(other),
    }
}

/// Byte length of an instruction, from the mnemonic alone (pass one
/// needs sizes before symbol values are known). Must agree with
/// `encode` exactly, or pass one's location counter drifts from pass
/// two's and every label points at the wrong byte. The 2-byte forms are
/// MVI, the immediate arithmetic/logic ops and IN/OUT (port in the
/// second byte: DBh/D3h per the reference opcode table); the 16-bit
/// loads/stores, jumps and calls are 3 bytes; everything else (including
/// RST, whose operand selects the opcode byte) is 1 byte.
pub fn size(mn: &str) -> Option<usize> {
    Some(match mn {
        "MVI" | "ADI" | "ACI" | "SUI" | "SBI" | "ANI" | "XRI" | "ORI" | "CPI" | "IN" | "OUT" => 2,
        "LXI" | "STA" | "LDA" | "SHLD" | "LHLD" | "JMP" | "CALL" | "JZ" | "JNZ" | "JC" | "JNC"
        | "JPO" | "JPE" | "JP" | "JM" | "CZ" | "CNZ" | "CC" | "CNC" | "CPO" | "CPE" | "CP"
        | "CM" => 3,
        "NOP" | "HLT" | "RLC" | "RRC" | "RAL" | "RAR" | "DAA" | "CMA" | "STC" | "CMC" | "XCHG"
        | "XTHL" | "SPHL" | "PCHL" | "RET" | "RZ" | "RNZ" | "RC" | "RNC" | "RPO" | "RPE" | "RP"
        | "RM" | "DI" | "EI" | "STAX" | "LDAX" | "INX" | "DCX" | "DAD" | "PUSH" | "POP" | "ADD"
        | "ADC" | "SUB" | "SBB" | "ANA" | "XRA" | "ORA" | "CMP" | "INR" | "DCR" | "RST" | "MOV" => {
            1
        }
        _ => return None,
    })
}

fn too_many(raw: &[&str], n: usize, mn: &str) -> Result<(), String> {
    if raw.len() > n {
        Err(format!(
            "{mn}: expected at most {n} operand(s), got {}",
            raw.len()
        ))
    } else {
        Ok(())
    }
}

fn too_few(raw: &[&str], n: usize, mn: &str) -> Result<(), String> {
    if raw.len() < n {
        Err(format!("{mn}: expected {n} operand(s), got {}", raw.len()))
    } else {
        Ok(())
    }
}

/// Encode one instruction. `raw` are the trimmed operand strings (empty
/// for operand-less instructions); `resolve` evaluates an expression
/// operand to its numeric value.
pub fn encode(
    mn: &str,
    raw: &[&str],
    resolve: &dyn Fn(&str) -> Result<i32, String>,
) -> Result<Vec<u8>, String> {
    let imm = |s: &str| -> Result<u8, String> {
        let v = resolve(s)?;
        if !(0..=255).contains(&v) {
            Err(format!("operand {v} does not fit in a byte"))
        } else {
            Ok(v as u8)
        }
    };
    let word = |s: &str| -> Result<u16, String> {
        // DRI keeps expression values 16-bit (EVALUE is a memory
        // word), so `lxi b,-(fcblen-extnum)` wraps to FFECh.
        let v = resolve(s)?;
        Ok(v as u16)
    };
    // DRI evaluates every operand as an expression (OPAND), so a
    // register may arrive as a symbol: OS3BDOS.ASM writes `mov
    // arecl,m` with `arecl equ c` — the literal name first, then the
    // expression's value (register codes 0-7).
    let r = |s: &str, mn: &str| -> Result<u8, String> {
        if let Some(v) = reg(s) {
            return Ok(v);
        }
        let v = resolve(s)?;
        if (0..=7).contains(&v) {
            Ok(v as u8)
        } else {
            Err(format!("{mn}: '{s}' is not a register"))
        }
    };
    // Register pairs likewise: `dad crech` with `crech equ d`
    // resolves to D's value 2, whose pair code is 1 (value >> 1).
    let p = |s: &str, mn: &str| -> Result<u8, String> {
        if let Some(v) = rp(s) {
            return Ok(v);
        }
        let v = resolve(s)?;
        if v % 2 == 0 && (0..=6).contains(&v) {
            Ok((v / 2) as u8)
        } else {
            Err(format!("{mn}: '{s}' is not a register pair"))
        }
    };

    match mn {
        // ---- single-byte instructions
        "NOP" => Ok(vec![0x00]),
        "HLT" => Ok(vec![0x76]),
        "RLC" => Ok(vec![0x07]),
        "RRC" => Ok(vec![0x0F]),
        "RAL" => Ok(vec![0x17]),
        "RAR" => Ok(vec![0x1F]),
        "DAA" => Ok(vec![0x27]),
        "CMA" => Ok(vec![0x2F]),
        "STC" => Ok(vec![0x37]),
        "CMC" => Ok(vec![0x3F]),
        "XCHG" => Ok(vec![0xEB]),
        "XTHL" => Ok(vec![0xE3]),
        "SPHL" => Ok(vec![0xF9]),
        "PCHL" => Ok(vec![0xE9]),
        "RET" => Ok(vec![0xC9]),
        "RZ" => Ok(vec![0xC8]),
        "RNZ" => Ok(vec![0xC0]),
        "RC" => Ok(vec![0xD8]),
        "RNC" => Ok(vec![0xD0]),
        "RPO" => Ok(vec![0xE0]),
        "RPE" => Ok(vec![0xE8]),
        "RP" => Ok(vec![0xF0]),
        "RM" => Ok(vec![0xF8]),
        "DI" => Ok(vec![0xF3]),
        "EI" => Ok(vec![0xFB]),

        // ---- data transfer: MOV r1,r2 / MVI r,byte
        "MOV" => {
            too_few(raw, 2, mn)?;
            too_many(raw, 2, mn)?;
            let d = r(raw[0], mn)?;
            let s = r(raw[1], mn)?;
            Ok(vec![0x40 | (d << 3) | s])
        }
        "MVI" => {
            too_few(raw, 2, mn)?;
            too_many(raw, 2, mn)?;
            let d = r(raw[0], mn)?;
            // MVI M,dd is valid (opcode 36h): it stores the immediate at
            // the address in HL. The PRN shows `MVI M,055H` -> 36 55.
            Ok(vec![0x06 | (d << 3), imm(raw[1])?])
        }

        // ---- 16-bit loads/stores and register pairs
        "LXI" => {
            too_few(raw, 2, mn)?;
            too_many(raw, 2, mn)?;
            let rp = p(raw[0], mn)?;
            let v = word(raw[1])?;
            Ok(vec![0x01 | (rp << 4), v as u8, (v >> 8) as u8])
        }
        "STA" | "LDA" | "SHLD" | "LHLD" => {
            too_few(raw, 1, mn)?;
            too_many(raw, 1, mn)?;
            let op = match mn {
                "STA" => 0x32,
                "LDA" => 0x3A,
                "SHLD" => 0x22,
                _ => 0x2A,
            };
            let v = word(raw[0])?;
            Ok(vec![op, v as u8, (v >> 8) as u8])
        }
        "STAX" | "LDAX" => {
            too_few(raw, 1, mn)?;
            too_many(raw, 1, mn)?;
            let rp = p(raw[0], mn)?;
            if rp > 1 {
                return Err(format!("{mn}: only B and D are valid"));
            }
            let op = if mn == "STAX" { 0x02 } else { 0x0A };
            Ok(vec![op | (rp << 4)])
        }
        "INX" | "DCX" | "DAD" => {
            too_few(raw, 1, mn)?;
            too_many(raw, 1, mn)?;
            let rp = p(raw[0], mn)?;
            let op = match mn {
                "INX" => 0x03,
                "DCX" => 0x0B,
                _ => 0x09,
            };
            Ok(vec![op | (rp << 4)])
        }
        "PUSH" | "POP" => {
            too_few(raw, 1, mn)?;
            too_many(raw, 1, mn)?;
            // Expression operands too: `push ctrkh` with `ctrkh equ h`
            // resolves to H's value 4, pair code 2 — the C5 D5 E5 the
            // shipped CPM.SYS carries at its seek routine.
            let rp = match rp_psw(raw[0]) {
                Some(v) => v,
                None => {
                    let v = resolve(raw[0])?;
                    if v % 2 != 0 || !(0..=6).contains(&v) {
                        return Err(format!("{mn}: '{0}' is not B, D, H or PSW", raw[0]));
                    }
                    (v / 2) as u8
                }
            };
            let op = if mn == "PUSH" { 0xC5 } else { 0xC1 };
            Ok(vec![op | (rp << 4)])
        }

        // ---- arithmetic / logic with a register operand
        "ADD" | "ADC" | "SUB" | "SBB" | "ANA" | "XRA" | "ORA" | "CMP" => {
            too_few(raw, 1, mn)?;
            too_many(raw, 1, mn)?;
            let d = r(raw[0], mn)?;
            let op = match mn {
                "ADD" => 0x80,
                "ADC" => 0x88,
                "SUB" => 0x90,
                "SBB" => 0x98,
                "ANA" => 0xA0,
                "XRA" => 0xA8,
                "ORA" => 0xB0,
                _ => 0xB8,
            };
            Ok(vec![op | d])
        }
        "INR" | "DCR" => {
            too_few(raw, 1, mn)?;
            too_many(raw, 1, mn)?;
            let d = r(raw[0], mn)?;
            let op = if mn == "INR" { 0x04 } else { 0x05 };
            Ok(vec![op | (d << 3)])
        }

        // ---- port I/O: IN port = DB dd, OUT port = D3 dd (the port is
        // the second byte; reference opcode table `.git/openloop-ref/
        // 8080a-table.html`: 11011011 / 11010011, 10 T-states each).
        "IN" | "OUT" => {
            too_few(raw, 1, mn)?;
            too_many(raw, 1, mn)?;
            let op = if mn == "IN" { 0xDB } else { 0xD3 };
            Ok(vec![op, imm(raw[0])?])
        }

        // ---- immediate arithmetic / logic
        "ADI" | "ACI" | "SUI" | "SBI" | "ANI" | "XRI" | "ORI" | "CPI" => {
            too_few(raw, 1, mn)?;
            too_many(raw, 1, mn)?;
            let op = match mn {
                "ADI" => 0xC6,
                "ACI" => 0xCE,
                "SUI" => 0xD6,
                "SBI" => 0xDE,
                "ANI" => 0xE6,
                "XRI" => 0xEE,
                "ORI" => 0xF6,
                _ => 0xFE,
            };
            Ok(vec![op, imm(raw[0])?])
        }

        // ---- unconditional jumps / calls
        "JMP" => {
            too_few(raw, 1, mn)?;
            too_many(raw, 1, mn)?;
            let v = word(raw[0])?;
            Ok(vec![0xC3, v as u8, (v >> 8) as u8])
        }
        "CALL" => {
            too_few(raw, 1, mn)?;
            too_many(raw, 1, mn)?;
            let v = word(raw[0])?;
            Ok(vec![0xCD, v as u8, (v >> 8) as u8])
        }
        "RST" => {
            too_few(raw, 1, mn)?;
            too_many(raw, 1, mn)?;
            let n = imm(raw[0])?;
            if n > 7 {
                return Err("RST: operand must be 0 through 7".into());
            }
            Ok(vec![0xC7 | (n << 3)])
        }

        // ---- conditional jumps (Jcc = 11000CCC where CCC is the cond)
        "JZ" | "JNZ" | "JC" | "JNC" | "JPO" | "JPE" | "JP" | "JM" => {
            too_few(raw, 1, mn)?;
            too_many(raw, 1, mn)?;
            let op = match mn {
                "JNZ" => 0xC2,
                "JZ" => 0xCA,
                "JC" => 0xDA,
                "JNC" => 0xD2,
                "JPO" => 0xE2,
                "JPE" => 0xEA,
                "JP" => 0xF2,
                _ => 0xFA,
            };
            let v = word(raw[0])?;
            Ok(vec![op, v as u8, (v >> 8) as u8])
        }
        // ---- conditional calls (Ccc)
        "CZ" | "CNZ" | "CC" | "CNC" | "CPO" | "CPE" | "CP" | "CM" => {
            too_few(raw, 1, mn)?;
            too_many(raw, 1, mn)?;
            let op = match mn {
                "CZ" => 0xCC,
                "CNZ" => 0xC4,
                "CC" => 0xDC,
                "CNC" => 0xD4,
                "CPO" => 0xE4,
                "CPE" => 0xEC,
                "CP" => 0xF4,
                _ => 0xFC,
            };
            let v = word(raw[0])?;
            Ok(vec![op, v as u8, (v >> 8) as u8])
        }

        other => Err(format!("unknown mnemonic '{other}'")),
    }
}
