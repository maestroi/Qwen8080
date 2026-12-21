//! z80-asm: a two-pass assembler for Z80 source (standard Zilog
//! mnemonics).
//!
//! Pass one collects labels and `EQU` values and advances the location
//! counter using the same operand-shape dispatch as the encoder. Pass two
//! emits bytes and records source-to-address ranges.

mod expr;
mod lexer;
mod opcode;

use std::collections::{BTreeMap, HashMap};

#[derive(Debug, PartialEq, Eq)]
pub struct AsmError {
    pub line: usize,
    pub column: usize,
    pub msg: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceMapEntry {
    pub address: u16,
    pub length: u16,
    pub line: u32,
    pub column: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assembly {
    pub bytes: Vec<u8>,
    pub symbols: BTreeMap<String, u16>,
    pub source_map: Vec<SourceMapEntry>,
}

/// Assemble `source` for memory starting at `org`, returning the emitted
/// bytes from `org` through the last written byte.
pub fn assemble(source: &str, org: u16) -> Result<Vec<u8>, AsmError> {
    assemble_detailed(source, org).map(|a| a.bytes)
}

/// Assemble and return bytes, symbols and source-to-address ranges.
pub fn assemble_detailed(source: &str, org: u16) -> Result<Assembly, AsmError> {
    let source = match source.find('\u{1A}') {
        Some(i) => &source[..i],
        None => source,
    };
    let lines = parse(source)?;

    // ---- pass one: labels, EQU values and the location counter.
    let mut symbols: HashMap<String, i64> = HashMap::new();
    let mut lc: i64 = org as i64;
    let mut ended = false;
    let mut deferred: Vec<(usize, String, String, i64)> = Vec::new();
    for line in &lines {
        if ended {
            break;
        }
        if let Some(label) = &line.label {
            if line.mn != "EQU" {
                symbols.insert(label.clone(), lc);
            }
        }
        match line.mn.as_str() {
            "" => {}
            "ORG" => {
                let src = line
                    .ops
                    .first()
                    .ok_or_else(|| err(line, "ORG requires an operand"))?;
                lc = eval(src, &symbols, line.num, lc)?;
            }
            "EQU" => {
                let name = line
                    .label
                    .clone()
                    .ok_or_else(|| err(line, "EQU requires a label"))?;
                let rhs = line.ops.join(",");
                if rhs.trim().is_empty() {
                    return Err(err(line, "EQU requires an expression"));
                }
                match eval(&rhs, &symbols, line.num, lc) {
                    Ok(v) => {
                        symbols.insert(name, v);
                    }
                    Err(_) => deferred.push((line.num, name, rhs, lc)),
                }
            }
            "DB" => {
                let mut n = 0i64;
                for op in &line.ops {
                    if let Some(s) = string_literal(op) {
                        n += s.len() as i64;
                    } else {
                        n += 1;
                    }
                }
                lc += n;
            }
            "DW" => lc += 2 * line.ops.len() as i64,
            "DS" => {
                let src = line
                    .ops
                    .first()
                    .ok_or_else(|| err(line, "DS requires a count"))?;
                let n = eval(src, &symbols, line.num, lc)?;
                if n < 0 {
                    return Err(err(line, "DS count is negative"));
                }
                lc += n;
            }
            "END" => ended = true,
            mn => {
                let sz = opcode::size(mn, &line.ops).map_err(|e| AsmError {
                    line: line.num,
                    column: line.column,
                    msg: e,
                })?;
                lc += sz as i64;
            }
        }
    }
    for (num, name, rhs, dollar) in &deferred {
        let v = eval(rhs, &symbols, *num, *dollar).map_err(|e| AsmError {
            line: *num,
            column: 1,
            msg: e.msg,
        })?;
        symbols.insert(name.clone(), v);
    }

    // ---- pass two: emit bytes.
    let mut mem: Vec<u8> = Vec::new();
    let mut lc: i64 = org as i64;
    let mut ended = false;
    let mut source_map: Vec<SourceMapEntry> = Vec::new();
    for line in &lines {
        if ended {
            break;
        }
        let start_lc = lc;
        match line.mn.as_str() {
            "" | "EQU" => {}
            "ORG" => {
                let src = line
                    .ops
                    .first()
                    .ok_or_else(|| err(line, "ORG requires an operand"))?;
                lc = eval(src, &symbols, line.num, lc)?;
            }
            "DB" => {
                for op in &line.ops {
                    if let Some(s) = string_literal(op) {
                        for b in s.bytes() {
                            emit(&mut mem, org, lc, b, line.num)?;
                            lc += 1;
                        }
                    } else {
                        let v = eval(op, &symbols, line.num, lc)?;
                        if !(-128..=255).contains(&v) {
                            return Err(AsmError {
                                line: line.num,
                                column: line.column,
                                msg: format!("value {v} does not fit in a byte"),
                            });
                        }
                        emit(&mut mem, org, lc, v as u8, line.num)?;
                        lc += 1;
                    }
                }
            }
            "DW" => {
                for op in &line.ops {
                    let v = eval(op, &symbols, line.num, lc)?;
                    if !(-32768..=65535).contains(&v) {
                        return Err(AsmError {
                            line: line.num,
                            column: line.column,
                            msg: format!("value {v} does not fit in 16 bits"),
                        });
                    }
                    let w = v as u16;
                    emit(&mut mem, org, lc, w as u8, line.num)?;
                    lc += 1;
                    emit(&mut mem, org, lc, (w >> 8) as u8, line.num)?;
                    lc += 1;
                }
            }
            "DS" => {
                let src = line
                    .ops
                    .first()
                    .ok_or_else(|| err(line, "DS requires a count"))?;
                let n = eval(src, &symbols, line.num, lc)?;
                if n < 0 {
                    return Err(err(line, "DS count is negative"));
                }
                let fill = if let Some(op) = line.ops.get(1) {
                    let v = eval(op, &symbols, line.num, lc)?;
                    if !(-128..=255).contains(&v) {
                        return Err(AsmError {
                            line: line.num,
                            column: line.column,
                            msg: format!("fill value {v} does not fit in a byte"),
                        });
                    }
                    v as u8
                } else {
                    0
                };
                for _ in 0..n {
                    emit(&mut mem, org, lc, fill, line.num)?;
                    lc += 1;
                }
            }
            "END" => ended = true,
            mn => {
                let raw: Vec<&str> = line.ops.iter().map(String::as_str).collect();
                let bytes = opcode::encode(
                    mn,
                    &raw,
                    &|s| {
                        expr::eval(s, &|n| symbols.get(n).copied(), lc)
                            .map_err(|e| AsmError {
                                line: line.num,
                                column: 1,
                                msg: e,
                            })
                            .map_err(|e| e.msg)
                    },
                    lc,
                )
                .map_err(|e| AsmError {
                    line: line.num,
                    column: line.column,
                    msg: e,
                })?;
                for b in bytes {
                    emit(&mut mem, org, lc, b, line.num)?;
                    lc += 1;
                }
            }
        }
        if lc > start_lc && !matches!(line.mn.as_str(), "ORG" | "EQU" | "END" | "") {
            source_map.push(SourceMapEntry {
                address: start_lc as u16,
                length: (lc - start_lc) as u16,
                line: line.num as u32,
                column: line.column as u32,
            });
        }
    }

    let out_symbols = symbols
        .into_iter()
        .filter(|(_, v)| (0..=0xFFFF).contains(v))
        .map(|(name, v)| (name, v as u16))
        .collect::<BTreeMap<_, _>>();
    Ok(Assembly {
        bytes: mem,
        symbols: out_symbols,
        source_map,
    })
}

fn parse(source: &str) -> Result<Vec<lexer::Line>, AsmError> {
    let mut lines = Vec::new();
    for (i, raw) in source.lines().enumerate() {
        match lexer::parse_statements(i + 1, raw) {
            Ok(mut stmts) => lines.append(&mut stmts),
            Err(e) => {
                return Err(AsmError {
                    line: i + 1,
                    column: 1,
                    msg: e,
                });
            }
        }
    }
    Ok(lines)
}

fn eval(
    src: &str,
    symbols: &HashMap<String, i64>,
    num: usize,
    dollar: i64,
) -> Result<i64, AsmError> {
    expr::eval(src, &|n| symbols.get(n).copied(), dollar).map_err(|e| AsmError {
        line: num,
        column: 1,
        msg: e,
    })
}

fn string_literal(op: &str) -> Option<&str> {
    let b = op.as_bytes();
    if b.len() >= 2 && b[0] == b'\'' && b[b.len() - 1] == b'\'' {
        Some(&op[1..op.len() - 1])
    } else {
        None
    }
}

fn emit(mem: &mut Vec<u8>, org: u16, addr: i64, b: u8, line: usize) -> Result<(), AsmError> {
    if addr < org as i64 {
        return Err(AsmError {
            line,
            column: 1,
            msg: format!("address {addr:04X}h is below the program base {org:04X}h"),
        });
    }
    if addr > 0xFFFF {
        return Err(AsmError {
            line,
            column: 1,
            msg: format!("address {addr:04X}h is outside the 64K address space"),
        });
    }
    let off = (addr - org as i64) as usize;
    if mem.len() <= off {
        mem.resize(off + 1, 0);
    }
    mem[off] = b;
    Ok(())
}

fn err(line: &lexer::Line, msg: &str) -> AsmError {
    AsmError {
        line: line.num,
        column: line.column,
        msg: msg.to_string(),
    }
}
