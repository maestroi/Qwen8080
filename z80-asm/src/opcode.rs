//! Z80 instruction encoding (standard Zilog mnemonics).
//!
//! `size` and `encode` share the same dispatch so pass one's location
//! counter can never drift from the bytes pass two emits.

use crate::expr;

/// True when `mn` (already uppercased) is a Z80 mnemonic we encode.
pub fn is_mnemonic(mn: &str) -> bool {
    matches!(
        mn,
        "NOP"
            | "HALT"
            | "DI"
            | "EI"
            | "DAA"
            | "CPL"
            | "CCF"
            | "SCF"
            | "RLCA"
            | "RRCA"
            | "RLA"
            | "RRA"
            | "EXX"
            | "NEG"
            | "RETI"
            | "RETN"
            | "RLD"
            | "RRD"
            | "LDI"
            | "LDIR"
            | "LDD"
            | "LDDR"
            | "CPI"
            | "CPIR"
            | "CPD"
            | "CPDR"
            | "LD"
            | "PUSH"
            | "POP"
            | "EX"
            | "ADD"
            | "ADC"
            | "SUB"
            | "SBC"
            | "AND"
            | "XOR"
            | "OR"
            | "CP"
            | "INC"
            | "DEC"
            | "JP"
            | "JR"
            | "DJNZ"
            | "CALL"
            | "RET"
            | "RST"
            | "RLC"
            | "RRC"
            | "RL"
            | "RR"
            | "SLA"
            | "SRA"
            | "SLL"
            | "SRL"
            | "BIT"
            | "RES"
            | "SET"
            | "IM"
            | "IN"
            | "OUT"
    )
}

fn up(s: &str) -> String {
    s.trim().to_ascii_uppercase()
}

fn need(raw: &[&str], n: usize, mn: &str) -> Result<(), String> {
    if raw.len() < n {
        return Err(format!("{mn}: expected {n} operand(s), got {}", raw.len()));
    }
    if raw.len() > n {
        return Err(format!(
            "{mn}: expected at most {n} operand(s), got {}",
            raw.len()
        ));
    }
    Ok(())
}

fn reg8_code(s: &str) -> Option<u8> {
    match up(s).as_str() {
        "B" => Some(0),
        "C" => Some(1),
        "D" => Some(2),
        "E" => Some(3),
        "H" => Some(4),
        "L" => Some(5),
        "A" => Some(7),
        _ => None,
    }
}

fn rp_code(s: &str) -> Option<u8> {
    match up(s).as_str() {
        "BC" => Some(0),
        "DE" => Some(1),
        "HL" => Some(2),
        "SP" => Some(3),
        _ => None,
    }
}

fn cond_code(s: &str) -> Option<u8> {
    match up(s).as_str() {
        "NZ" => Some(0),
        "Z" => Some(1),
        "NC" => Some(2),
        "C" => Some(3),
        "PO" => Some(4),
        "PE" => Some(5),
        "P" => Some(6),
        "M" => Some(7),
        _ => None,
    }
}

fn prefix(idx: char) -> u8 {
    if idx == 'X' {
        0xDD
    } else {
        0xFD
    }
}

fn outer_parens(s: &str) -> Option<&str> {
    let t = s.trim();
    if !t.starts_with('(') || !t.ends_with(')') {
        return None;
    }
    let mut depth = 0i32;
    for (i, c) in t.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth < 0 {
                    return None;
                }
                if depth == 0 && i != t.len() - 1 {
                    return None;
                }
            }
            _ => {}
        }
    }
    if depth != 0 {
        return None;
    }
    Some(t[1..t.len() - 1].trim())
}

fn parse_index(s: &str) -> Option<(char, String)> {
    let inner = outer_parens(s)?;
    let up_inner = inner.trim().to_ascii_uppercase();
    let (idx, rest) = if let Some(r) = up_inner.strip_prefix("IX") {
        ('X', r)
    } else {
        ('Y', up_inner.strip_prefix("IY")?)
    };
    if rest
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return None;
    }
    let rest = rest.trim();
    let disp = if rest.is_empty() {
        "0".to_string()
    } else if let Some(r) = rest.strip_prefix('+') {
        let r = r.trim();
        if r.is_empty() {
            return None;
        }
        r.to_string()
    } else {
        let r = rest.strip_prefix('-')?.trim();
        if r.is_empty() {
            return None;
        }
        format!("0-({r})")
    };
    Some((idx, disp))
}

#[derive(Debug, Clone)]
enum Opnd {
    Reg8(u8),
    Half { iy: bool, code: u8 },
    IndHL,
    IndBC,
    IndDE,
    IndIndex(char, String),
    IndNN(String),
    RegPair(u8),
    RegAf,
    RegIx(bool),
    RegI,
    RegR,
    Expr(String),
}

fn classify(s: &str) -> Opnd {
    let t = s.trim();
    let u = t.to_ascii_uppercase();
    if let Some(r) = reg8_code(&u) {
        return Opnd::Reg8(r);
    }
    match u.as_str() {
        "(HL)" => return Opnd::IndHL,
        "(BC)" => return Opnd::IndBC,
        "(DE)" => return Opnd::IndDE,
        "IXH" => return Opnd::Half { iy: false, code: 4 },
        "IXL" => return Opnd::Half { iy: false, code: 5 },
        "IYH" => return Opnd::Half { iy: true, code: 4 },
        "IYL" => return Opnd::Half { iy: true, code: 5 },
        "BC" => return Opnd::RegPair(0),
        "DE" => return Opnd::RegPair(1),
        "HL" => return Opnd::RegPair(2),
        "SP" => return Opnd::RegPair(3),
        "AF" => return Opnd::RegAf,
        "IX" => return Opnd::RegIx(false),
        "IY" => return Opnd::RegIx(true),
        "I" => return Opnd::RegI,
        "R" => return Opnd::RegR,
        _ => {}
    }
    if let Some((idx, disp)) = parse_index(t) {
        return Opnd::IndIndex(idx, disp);
    }
    if let Some(inner) = outer_parens(t) {
        return Opnd::IndNN(inner.to_string());
    }
    Opnd::Expr(t.to_string())
}

fn le16(v: u16) -> [u8; 2] {
    [v as u8, (v >> 8) as u8]
}

/// Byte length of an instruction, computed through the same encoder in
/// measurement mode (propagate symbol values as zero, skip range checks).
pub fn size(mn: &str, ops: &[String]) -> Result<usize, String> {
    let raw: Vec<&str> = ops.iter().map(String::as_str).collect();
    encode_impl(mn, &raw, &|_| Ok(0), 0, true).map(|b| b.len())
}

/// Encode one instruction. `pc` is the instruction's address (for relative
/// branches); `resolve` evaluates expression operands.
pub fn encode(
    mn: &str,
    raw: &[&str],
    resolve: &dyn Fn(&str) -> Result<i64, String>,
    pc: i64,
) -> Result<Vec<u8>, String> {
    encode_impl(mn, raw, resolve, pc, false)
}

fn encode_impl(
    mn: &str,
    raw: &[&str],
    resolve: &dyn Fn(&str) -> Result<i64, String>,
    pc: i64,
    measure: bool,
) -> Result<Vec<u8>, String> {
    let val = |s: &str| -> Result<i64, String> {
        if measure {
            Ok(0)
        } else {
            resolve(s)
        }
    };
    let imm8 = |s: &str| -> Result<u8, String> {
        let v = val(s)?;
        if !measure && !(-128..=255).contains(&v) {
            return Err(format!("operand {v} does not fit in a byte"));
        }
        Ok(v as u8)
    };
    let imm16 = |s: &str| -> Result<u16, String> {
        let v = val(s)?;
        if !measure && !(-32768..=65535).contains(&v) {
            return Err(format!("operand {v} does not fit in 16 bits"));
        }
        Ok(v as u16)
    };
    let disp8 = |s: &str| -> Result<u8, String> {
        let v = val(s)?;
        if !measure && !(-128..=127).contains(&v) {
            return Err(format!("indexed displacement {v} out of range -128..127"));
        }
        Ok((v as i8) as u8)
    };
    let rel8 = |s: &str| -> Result<u8, String> {
        if measure {
            return Ok(0);
        }
        let t = s.trim();
        let v = val(t)?;
        let offset = if t.starts_with('-') && expr::is_number_literal(t) {
            v
        } else {
            v - (pc + 2)
        };
        if !(-128..=127).contains(&offset) {
            return Err(format!(
                "relative branch target out of range (offset {offset})"
            ));
        }
        Ok((offset as i8) as u8)
    };
    let bit_num = |s: &str| -> Result<u8, String> {
        let v = val(s)?;
        if !measure && !(0..=7).contains(&v) {
            return Err(format!("bit number {v} out of range 0..7"));
        }
        Ok(v as u8)
    };
    let cond = |s: &str, mn: &str| -> Result<u8, String> {
        cond_code(s).ok_or_else(|| format!("{mn}: '{s}' is not a condition"))
    };

    match mn {
        // ---- implied / single-byte instructions
        "NOP" => {
            need(raw, 0, mn)?;
            Ok(vec![0x00])
        }
        "HALT" => {
            need(raw, 0, mn)?;
            Ok(vec![0x76])
        }
        "DI" => {
            need(raw, 0, mn)?;
            Ok(vec![0xF3])
        }
        "EI" => {
            need(raw, 0, mn)?;
            Ok(vec![0xFB])
        }
        "DAA" => {
            need(raw, 0, mn)?;
            Ok(vec![0x27])
        }
        "CPL" => {
            need(raw, 0, mn)?;
            Ok(vec![0x2F])
        }
        "CCF" => {
            need(raw, 0, mn)?;
            Ok(vec![0x3F])
        }
        "SCF" => {
            need(raw, 0, mn)?;
            Ok(vec![0x37])
        }
        "RLCA" => {
            need(raw, 0, mn)?;
            Ok(vec![0x07])
        }
        "RRCA" => {
            need(raw, 0, mn)?;
            Ok(vec![0x0F])
        }
        "RLA" => {
            need(raw, 0, mn)?;
            Ok(vec![0x17])
        }
        "RRA" => {
            need(raw, 0, mn)?;
            Ok(vec![0x1F])
        }
        "EXX" => {
            need(raw, 0, mn)?;
            Ok(vec![0xD9])
        }
        "NEG" => {
            need(raw, 0, mn)?;
            Ok(vec![0xED, 0x44])
        }
        "RETI" => {
            need(raw, 0, mn)?;
            Ok(vec![0xED, 0x4D])
        }
        "RETN" => {
            need(raw, 0, mn)?;
            Ok(vec![0xED, 0x45])
        }
        "RLD" => {
            need(raw, 0, mn)?;
            Ok(vec![0xED, 0x6F])
        }
        "RRD" => {
            need(raw, 0, mn)?;
            Ok(vec![0xED, 0x67])
        }
        "LDI" => {
            need(raw, 0, mn)?;
            Ok(vec![0xED, 0xA0])
        }
        "LDIR" => {
            need(raw, 0, mn)?;
            Ok(vec![0xED, 0xB0])
        }
        "LDD" => {
            need(raw, 0, mn)?;
            Ok(vec![0xED, 0xA8])
        }
        "LDDR" => {
            need(raw, 0, mn)?;
            Ok(vec![0xED, 0xB8])
        }
        "CPI" => {
            need(raw, 0, mn)?;
            Ok(vec![0xED, 0xA1])
        }
        "CPIR" => {
            need(raw, 0, mn)?;
            Ok(vec![0xED, 0xB1])
        }
        "CPD" => {
            need(raw, 0, mn)?;
            Ok(vec![0xED, 0xA9])
        }
        "CPDR" => {
            need(raw, 0, mn)?;
            Ok(vec![0xED, 0xB9])
        }

        // ---- 8/16-bit load group
        "LD" => {
            need(raw, 2, mn)?;
            let d = classify(raw[0]);
            let s = classify(raw[1]);
            match (d, s) {
                (Opnd::Reg8(d), Opnd::Reg8(s)) => Ok(vec![0x40 | (d << 3) | s]),
                (Opnd::Half { iy, code }, Opnd::Reg8(s)) => Ok(vec![
                    prefix(if iy { 'Y' } else { 'X' }),
                    0x40 | (code << 3) | s,
                ]),
                (Opnd::Reg8(d), Opnd::Half { iy, code }) => Ok(vec![
                    prefix(if iy { 'Y' } else { 'X' }),
                    0x40 | (d << 3) | code,
                ]),
                (Opnd::Half { iy: iy1, code: c1 }, Opnd::Half { iy: iy2, code: c2 }) => {
                    if iy1 != iy2 {
                        return Err("LD: mixed IX and IY half registers".into());
                    }
                    Ok(vec![
                        prefix(if iy1 { 'Y' } else { 'X' }),
                        0x40 | (c1 << 3) | c2,
                    ])
                }
                (Opnd::Reg8(d), Opnd::IndHL) => Ok(vec![0x40 | (d << 3) | 6]),
                (Opnd::IndHL, Opnd::Reg8(s)) => Ok(vec![0x40 | (6 << 3) | s]),
                (Opnd::IndHL, Opnd::Expr(e)) => Ok(vec![0x36, imm8(&e)?]),
                (Opnd::Reg8(d), Opnd::Expr(e)) => Ok(vec![0x06 | (d << 3), imm8(&e)?]),
                (Opnd::Reg8(7), Opnd::IndBC) => Ok(vec![0x0A]),
                (Opnd::Reg8(7), Opnd::IndDE) => Ok(vec![0x1A]),
                (Opnd::IndBC, Opnd::Reg8(7)) => Ok(vec![0x02]),
                (Opnd::IndDE, Opnd::Reg8(7)) => Ok(vec![0x12]),
                (Opnd::IndNN(nn), Opnd::Reg8(7)) => {
                    let [lo, hi] = le16(imm16(&nn)?);
                    Ok(vec![0x32, lo, hi])
                }
                (Opnd::Reg8(7), Opnd::IndNN(nn)) => {
                    let [lo, hi] = le16(imm16(&nn)?);
                    Ok(vec![0x3A, lo, hi])
                }
                (Opnd::IndNN(nn), Opnd::RegPair(2)) => {
                    let [lo, hi] = le16(imm16(&nn)?);
                    Ok(vec![0x22, lo, hi])
                }
                (Opnd::RegPair(2), Opnd::IndNN(nn)) => {
                    let [lo, hi] = le16(imm16(&nn)?);
                    Ok(vec![0x2A, lo, hi])
                }
                (Opnd::IndNN(nn), Opnd::RegPair(rp)) if rp != 2 => {
                    let [lo, hi] = le16(imm16(&nn)?);
                    Ok(vec![0xED, 0x43 | (rp << 4), lo, hi])
                }
                (Opnd::RegPair(rp), Opnd::IndNN(nn)) if rp != 2 => {
                    let [lo, hi] = le16(imm16(&nn)?);
                    Ok(vec![0xED, 0x4B | (rp << 4), lo, hi])
                }
                (Opnd::IndNN(nn), Opnd::RegIx(iy)) => {
                    let [lo, hi] = le16(imm16(&nn)?);
                    Ok(vec![prefix(if iy { 'Y' } else { 'X' }), 0x22, lo, hi])
                }
                (Opnd::RegIx(iy), Opnd::IndNN(nn)) => {
                    let [lo, hi] = le16(imm16(&nn)?);
                    Ok(vec![prefix(if iy { 'Y' } else { 'X' }), 0x2A, lo, hi])
                }
                (Opnd::RegPair(rp), Opnd::Expr(e)) => {
                    let [lo, hi] = le16(imm16(&e)?);
                    Ok(vec![0x01 | (rp << 4), lo, hi])
                }
                (Opnd::RegIx(iy), Opnd::Expr(e)) => {
                    let [lo, hi] = le16(imm16(&e)?);
                    Ok(vec![prefix(if iy { 'Y' } else { 'X' }), 0x21, lo, hi])
                }
                (Opnd::Reg8(7), Opnd::RegI) => Ok(vec![0xED, 0x57]),
                (Opnd::Reg8(7), Opnd::RegR) => Ok(vec![0xED, 0x5F]),
                (Opnd::RegI, Opnd::Reg8(7)) => Ok(vec![0xED, 0x47]),
                (Opnd::RegR, Opnd::Reg8(7)) => Ok(vec![0xED, 0x4F]),
                (Opnd::RegPair(3), Opnd::RegPair(2)) => Ok(vec![0xF9]),
                (Opnd::RegPair(3), Opnd::RegIx(iy)) => {
                    Ok(vec![prefix(if iy { 'Y' } else { 'X' }), 0xF9])
                }
                (Opnd::IndIndex(idx, disp), Opnd::Reg8(s)) => {
                    Ok(vec![prefix(idx), 0x70 | s, disp8(&disp)?])
                }
                (Opnd::Reg8(d), Opnd::IndIndex(idx, disp)) => {
                    Ok(vec![prefix(idx), 0x46 | (d << 3), disp8(&disp)?])
                }
                (Opnd::IndIndex(idx, disp), Opnd::Expr(e)) => {
                    Ok(vec![prefix(idx), 0x36, disp8(&disp)?, imm8(&e)?])
                }
                _ => Err(format!(
                    "LD: unsupported operands '{}', '{}'",
                    raw[0], raw[1]
                )),
            }
        }

        // ---- stack
        "PUSH" | "POP" => {
            need(raw, 1, mn)?;
            let base = if mn == "PUSH" { 0xC5 } else { 0xC1 };
            let idx_base = if mn == "PUSH" { 0xE5 } else { 0xE1 };
            match classify(raw[0]) {
                Opnd::RegPair(rp) => Ok(vec![base | (rp << 4)]),
                Opnd::RegAf => Ok(vec![base | (3 << 4)]),
                Opnd::RegIx(iy) => Ok(vec![prefix(if iy { 'Y' } else { 'X' }), idx_base]),
                _ => Err(format!("{mn}: '{}' is not a register pair", raw[0])),
            }
        }

        // ---- exchange
        "EX" => {
            need(raw, 2, mn)?;
            let a = up(raw[0]);
            let b = up(raw[1]);
            if (a == "AF" && b == "AF'") || (a == "AF'" && b == "AF") {
                Ok(vec![0x08])
            } else if (a == "DE" && b == "HL") || (a == "HL" && b == "DE") {
                Ok(vec![0xEB])
            } else if (a == "(SP)" && b == "HL") || (a == "HL" && b == "(SP)") {
                Ok(vec![0xE3])
            } else if (a == "(SP)" && b == "IX") || (a == "IX" && b == "(SP)") {
                Ok(vec![0xDD, 0xE3])
            } else if (a == "(SP)" && b == "IY") || (a == "IY" && b == "(SP)") {
                Ok(vec![0xFD, 0xE3])
            } else {
                Err(format!(
                    "EX: unsupported operands '{}', '{}'",
                    raw[0], raw[1]
                ))
            }
        }

        // ---- 16-bit ALU forms (must precede the 8-bit ALU arm)
        "ADD" | "ADC" | "SBC"
            if raw.len() == 2 && matches!(up(raw[0]).as_str(), "HL" | "IX" | "IY") =>
        {
            let dest = up(raw[0]);
            let src = up(raw[1]);
            if mn == "ADD" {
                match dest.as_str() {
                    "HL" => {
                        let rp = rp_code(&src)
                            .ok_or_else(|| format!("ADD: '{}' is not a register pair", raw[1]))?;
                        Ok(vec![0x09 | (rp << 4)])
                    }
                    "IX" => {
                        let rp = match src.as_str() {
                            "BC" => 0,
                            "DE" => 1,
                            "IX" => 2,
                            "SP" => 3,
                            _ => return Err(format!("ADD IX: '{}' is not BC/DE/IX/SP", raw[1])),
                        };
                        Ok(vec![0xDD, 0x09 | (rp << 4)])
                    }
                    _ => {
                        let rp = match src.as_str() {
                            "BC" => 0,
                            "DE" => 1,
                            "IY" => 2,
                            "SP" => 3,
                            _ => return Err(format!("ADD IY: '{}' is not BC/DE/IY/SP", raw[1])),
                        };
                        Ok(vec![0xFD, 0x09 | (rp << 4)])
                    }
                }
            } else {
                if dest != "HL" {
                    return Err(format!("{mn}: only HL supports 16-bit {mn}"));
                }
                let rp = rp_code(&src)
                    .ok_or_else(|| format!("{mn}: '{}' is not a register pair", raw[1]))?;
                let base = if mn == "ADC" { 0x4A } else { 0x42 };
                Ok(vec![0xED, base | (rp << 4)])
            }
        }

        // ---- 8-bit ALU / arithmetic
        "ADD" | "ADC" | "SUB" | "SBC" | "AND" | "XOR" | "OR" | "CP" => {
            let (base, imm_op) = match mn {
                "ADD" => (0x80u8, 0xC6u8),
                "ADC" => (0x88, 0xCE),
                "SUB" => (0x90, 0xD6),
                "SBC" => (0x98, 0xDE),
                "AND" => (0xA0, 0xE6),
                "XOR" => (0xA8, 0xEE),
                "OR" => (0xB0, 0xF6),
                _ => (0xB8, 0xFE),
            };
            let rhs = match raw.len() {
                1 => raw[0],
                2 => {
                    if up(raw[0]) != "A" {
                        return Err(format!("{mn}: destination must be A"));
                    }
                    raw[1]
                }
                _ => return Err(format!("{mn}: expected 1 or 2 operands")),
            };
            match classify(rhs) {
                Opnd::Reg8(r) => Ok(vec![base | r]),
                Opnd::IndHL => Ok(vec![base | 6]),
                Opnd::Half { iy, code } => {
                    Ok(vec![prefix(if iy { 'Y' } else { 'X' }), base | code])
                }
                Opnd::IndIndex(idx, disp) => Ok(vec![prefix(idx), base | 6, disp8(&disp)?]),
                Opnd::Expr(e) => Ok(vec![imm_op, imm8(&e)?]),
                _ => Err(format!("{mn}: unsupported operand '{}'", rhs)),
            }
        }

        "INC" | "DEC" => {
            need(raw, 1, mn)?;
            let inc = mn == "INC";
            match classify(raw[0]) {
                Opnd::Reg8(r) => {
                    let op = if inc { 0x04 } else { 0x05 };
                    Ok(vec![op | (r << 3)])
                }
                Opnd::IndHL => {
                    let op = if inc { 0x34 } else { 0x35 };
                    Ok(vec![op])
                }
                Opnd::Half { iy, code } => {
                    let op = if inc { 0x04 } else { 0x05 };
                    Ok(vec![prefix(if iy { 'Y' } else { 'X' }), op | (code << 3)])
                }
                Opnd::IndIndex(idx, disp) => {
                    let op = if inc { 0x34 } else { 0x35 };
                    Ok(vec![prefix(idx), op, disp8(&disp)?])
                }
                Opnd::RegPair(rp) => {
                    let op = if inc { 0x03 } else { 0x0B };
                    Ok(vec![op | (rp << 4)])
                }
                Opnd::RegIx(iy) => {
                    let op = if inc { 0x23 } else { 0x2B };
                    Ok(vec![prefix(if iy { 'Y' } else { 'X' }), op])
                }
                _ => Err(format!("{mn}: unsupported operand '{}'", raw[0])),
            }
        }

        // ---- control flow
        "JP" => match raw.len() {
            1 => {
                if let Opnd::IndHL = classify(raw[0]) {
                    return Ok(vec![0xE9]);
                }
                if let Opnd::IndIndex(idx, _) = classify(raw[0]) {
                    let inner_ok = outer_parens(raw[0])
                        .map(|s| up(s) == "IX" || up(s) == "IY")
                        .unwrap_or(false);
                    if inner_ok {
                        return Ok(vec![prefix(idx), 0xE9]);
                    }
                }
                let [lo, hi] = le16(imm16(raw[0])?);
                Ok(vec![0xC3, lo, hi])
            }
            2 => {
                let cc = cond(raw[0], mn)?;
                let [lo, hi] = le16(imm16(raw[1])?);
                Ok(vec![0xC2 | (cc << 3), lo, hi])
            }
            _ => Err("JP: expected 1 or 2 operands".into()),
        },
        "JR" => match raw.len() {
            1 => Ok(vec![0x18, rel8(raw[0])?]),
            2 => {
                let base = match up(raw[0]).as_str() {
                    "NZ" => 0x20,
                    "Z" => 0x28,
                    "NC" => 0x30,
                    "C" => 0x38,
                    _ => return Err(format!("JR: '{}' is not NZ/Z/NC/C", raw[0])),
                };
                Ok(vec![base, rel8(raw[1])?])
            }
            _ => Err("JR: expected 1 or 2 operands".into()),
        },
        "DJNZ" => {
            need(raw, 1, mn)?;
            Ok(vec![0x10, rel8(raw[0])?])
        }
        "CALL" => match raw.len() {
            1 => {
                let [lo, hi] = le16(imm16(raw[0])?);
                Ok(vec![0xCD, lo, hi])
            }
            2 => {
                let cc = cond(raw[0], mn)?;
                let [lo, hi] = le16(imm16(raw[1])?);
                Ok(vec![0xC4 | (cc << 3), lo, hi])
            }
            _ => Err("CALL: expected 1 or 2 operands".into()),
        },
        "RET" => match raw.len() {
            0 => Ok(vec![0xC9]),
            1 => {
                let cc = cond(raw[0], mn)?;
                Ok(vec![0xC0 | (cc << 3)])
            }
            _ => Err("RET: expected 0 or 1 operand".into()),
        },
        "RST" => {
            need(raw, 1, mn)?;
            if measure {
                return Ok(vec![0xC7]);
            }
            let v = val(raw[0])?;
            let p = if (0..=7).contains(&v) {
                v * 8
            } else if (0..=0x38).contains(&v) && v % 8 == 0 {
                v
            } else {
                return Err(format!("RST: invalid restart address {v}"));
            };
            Ok(vec![0xC7 | (p as u8)])
        }

        // ---- CB rotates / shifts
        "RLC" | "RRC" | "RL" | "RR" | "SLA" | "SRA" | "SLL" | "SRL" => {
            need(raw, 1, mn)?;
            let base = match mn {
                "RLC" => 0x00u8,
                "RRC" => 0x08,
                "RL" => 0x10,
                "RR" => 0x18,
                "SLA" => 0x20,
                "SRA" => 0x28,
                "SLL" => 0x30,
                _ => 0x38,
            };
            match classify(raw[0]) {
                Opnd::Reg8(r) => Ok(vec![0xCB, base | r]),
                Opnd::IndHL => Ok(vec![0xCB, base | 6]),
                Opnd::IndIndex(idx, disp) => Ok(vec![prefix(idx), 0xCB, disp8(&disp)?, base | 6]),
                _ => Err(format!("{mn}: unsupported operand '{}'", raw[0])),
            }
        }
        "BIT" | "RES" | "SET" => {
            need(raw, 2, mn)?;
            let base = match mn {
                "BIT" => 0x40u8,
                "RES" => 0x80,
                _ => 0xC0,
            };
            let b = bit_num(raw[0])?;
            match classify(raw[1]) {
                Opnd::Reg8(r) => Ok(vec![0xCB, base | (b << 3) | r]),
                Opnd::IndHL => Ok(vec![0xCB, base | (b << 3) | 6]),
                Opnd::IndIndex(idx, disp) => {
                    Ok(vec![prefix(idx), 0xCB, disp8(&disp)?, base | (b << 3) | 6])
                }
                _ => Err(format!("{mn}: unsupported operand '{}'", raw[1])),
            }
        }

        // ---- ED interrupt control / I/O
        "IM" => {
            need(raw, 1, mn)?;
            let v = val(raw[0])?;
            let mode = if measure {
                1
            } else {
                if !(0..=2).contains(&v) {
                    return Err(format!("IM: invalid interrupt mode {v}"));
                }
                v
            };
            let op = match mode {
                0 => 0x46,
                1 => 0x56,
                _ => 0x5E,
            };
            Ok(vec![0xED, op])
        }
        "IN" => {
            need(raw, 2, mn)?;
            let a = up(raw[0]);
            let b_raw = raw[1].trim();
            let b = up(b_raw);
            if b == "(C)" {
                let r = reg8_code(&a)
                    .ok_or_else(|| format!("IN: '{}' is not an 8-bit register", raw[0]))?;
                return Ok(vec![0xED, 0x40 | (r << 3)]);
            }
            if a == "A" {
                let inner = outer_parens(b_raw)
                    .ok_or_else(|| format!("IN: port '{}' must be parenthesised", raw[1]))?;
                return Ok(vec![0xDB, imm8(inner)?]);
            }
            Err(format!(
                "IN: unsupported operands '{}', '{}'",
                raw[0], raw[1]
            ))
        }
        "OUT" => {
            need(raw, 2, mn)?;
            let a_raw = raw[0].trim();
            let a = up(a_raw);
            let b = up(raw[1]);
            if a == "(C)" {
                let r = reg8_code(&b)
                    .ok_or_else(|| format!("OUT: '{}' is not an 8-bit register", raw[1]))?;
                return Ok(vec![0xED, 0x41 | (r << 3)]);
            }
            if b == "A" {
                let inner = outer_parens(a_raw)
                    .ok_or_else(|| format!("OUT: port '{}' must be parenthesised", raw[0]))?;
                return Ok(vec![0xD3, imm8(inner)?]);
            }
            Err(format!(
                "OUT: unsupported operands '{}', '{}'",
                raw[0], raw[1]
            ))
        }

        other => Err(format!("unknown mnemonic '{other}'")),
    }
}
