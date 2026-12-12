//! i8080-asm: a two-pass assembler for 8080 source (Intel mnemonics).
//!
//! M7 replaces the skeleton: `assemble` now really assembles. The syntax
//! is the one TST8080.ASM uses (GOAL.md) — labels with or without a
//! colon, `;` comments, the directives ORG / EQU / DB / DW / DS / END,
//! Intel numbers (`0FFH`, decimal), and expressions over labels and EQU
//! symbols (`TEMPP+256`, `(TEMP0 / 0FFH)`).
//!
//! Two passes, because TST8080 forward-references (`STACK EQU
//! TEMPP+256`, `DW BOT` before `BOT:`):
//!
//! 1. pass one walks every line to collect address labels and advance the
//!    location counter (DB/DW/DS sizes and instruction lengths need no
//!    symbol values);
//! 2. EQU value symbols are then evaluated (labels all known), and
//!    pass two emits bytes with every expression resolvable.
//!
//! The bytes are the ground truth: `tests/m7_tst8080.rs` compares the
//! assembled TST8080.ASM against the reference TST8080.COM and
//! TST8080.PRN, and every opcode in `opcode.rs` was checked against the
//! listing.

mod expr;
mod lexer;
mod opcode;

use std::collections::HashMap;

/// An assembler error: which source line, and what is wrong with it.
#[derive(Debug, PartialEq, Eq)]
pub struct AsmError {
    /// 1-based source line number.
    pub line: usize,
    /// What is wrong, in one line.
    pub msg: String,
}

/// Assemble `source` for memory starting at `org`, returning the bytes
/// from `org` up to the last emitted byte (unwritten gaps read as zero).
pub fn assemble(source: &str, org: u16) -> Result<Vec<u8>, AsmError> {
    let lines = parse(source)?;

    // ---- pass one: labels and the location counter.
    let mut symbols: HashMap<String, i32> = HashMap::new();
    let mut lc: i32 = org as i32;
    // EQU lines are deferred: their expression may reference a label
    // defined later (`STACK EQU TEMPP+256`).
    let mut eques: Vec<(usize, String, String)> = Vec::new(); // (line, label, expr)
    let mut ended = false;
    for line in &lines {
        if ended {
            break;
        }
        if let Some(lbl) = &line.label {
            if line.mn != "EQU" {
                symbols.entry(lbl.clone()).or_insert(lc);
            }
        }
        match line.mn.as_str() {
            "ORG" => lc = eval_line(line, &symbols)?,
            "EQU" => eques.push((
                line.num,
                line.label.clone().unwrap_or_default(),
                line.ops.join(","),
            )),
            "DB" => lc += db_size(&line.ops)? as i32,
            "DW" => lc += 2 * line.ops.len() as i32,
            "DS" => lc += eval_line(line, &symbols)?,
            "END" => ended = true,
            _ => lc += opcode::size(&line.mn).ok_or_else(|| err(line, "unknown mnemonic"))? as i32,
        }
    }
    // Evaluate the EQU symbols now that every label is known, in
    // definition order so a later EQU may use an earlier one.
    for (num, name, rhs) in &eques {
        let value = expr::eval(rhs, &|n| symbols.get(n).copied())
            .map_err(|e| AsmError { line: *num, msg: e })?;
        symbols.insert(name.clone(), value);
    }

    // ---- pass two: emit bytes.
    let mut mem: Vec<u8> = Vec::new();
    let mut lc: i32 = org as i32;
    let mut ended = false;
    for line in &lines {
        if ended {
            break;
        }
        match line.mn.as_str() {
            "ORG" => lc = eval_line(line, &symbols)?,
            "EQU" => {} // value already in `symbols`
            "DB" => {
                for op in &line.ops {
                    match string_literal(op) {
                        Some(s) => {
                            for &b in s.as_bytes() {
                                emit(&mut mem, org, lc, b)?;
                                lc += 1;
                            }
                        }
                        None => {
                            let v = eval_str(op, &symbols, line.num)?;
                            emit(&mut mem, org, lc, v as u8)?;
                            lc += 1;
                        }
                    }
                }
            }
            "DW" => {
                for op in &line.ops {
                    let v = eval_str(op, &symbols, line.num)? as u16;
                    emit(&mut mem, org, lc, v as u8)?;
                    lc += 1;
                    emit(&mut mem, org, lc, (v >> 8) as u8)?;
                    lc += 1;
                }
            }
            "DS" => {
                let n = eval_line(line, &symbols)?;
                if n < 0 {
                    return Err(err(line, "DS count is negative"));
                }
                for _ in 0..n {
                    emit(&mut mem, org, lc, 0)?;
                    lc += 1;
                }
            }
            "END" => ended = true,
            _ => {
                let raw: Vec<&str> = line.ops.iter().map(String::as_str).collect();
                let bytes = opcode::encode(&line.mn, &raw, &|s| {
                    eval_str(s, &symbols, line.num).map_err(|e| e.msg)
                })
                .map_err(|e| AsmError {
                    line: line.num,
                    msg: e,
                })?;
                for &b in &bytes {
                    emit(&mut mem, org, lc, b)?;
                    lc += 1;
                }
            }
        }
    }
    Ok(mem)
}

/// Parse every source line, reporting the first syntax error.
fn parse(source: &str) -> Result<Vec<lexer::Line>, AsmError> {
    let mut lines = Vec::new();
    for (i, raw) in source.lines().enumerate() {
        match lexer::parse_line(i + 1, raw) {
            Ok(Some(line)) => lines.push(line),
            Ok(None) => {}
            Err(e) => {
                return Err(AsmError {
                    line: i + 1,
                    msg: e,
                })
            }
        }
    }
    Ok(lines)
}

/// Evaluate a line's first operand (ORG / DS / single-value DB item).
fn eval_line(line: &lexer::Line, symbols: &HashMap<String, i32>) -> Result<i32, AsmError> {
    let src = line
        .ops
        .first()
        .ok_or_else(|| err(line, "missing operand"))?;
    eval_str(src, symbols, line.num)
}

/// Evaluate one expression string against `symbols`.
fn eval_str(src: &str, symbols: &HashMap<String, i32>, num: usize) -> Result<i32, AsmError> {
    expr::eval(src, &|n| symbols.get(n).copied()).map_err(|e| AsmError { line: num, msg: e })
}

/// A DB item that is a single-quoted string literal, e.g. `'AB$'`.
fn string_literal(op: &str) -> Option<&str> {
    let b = op.as_bytes();
    if b.len() >= 2 && b[0] == b'\'' && b[b.len() - 1] == b'\'' {
        Some(&op[1..op.len() - 1])
    } else {
        None
    }
}

/// Bytes a DB directive emits: each string literal contributes its
/// length, every other item (number or expression) one byte.
fn db_size(ops: &[String]) -> Result<usize, AsmError> {
    let mut n = 0;
    for op in ops {
        n += match string_literal(op) {
            Some(s) => s.len(),
            None => 1,
        };
    }
    Ok(n)
}

/// Write one byte at `addr` into the image rooted at `org`.
fn emit(mem: &mut Vec<u8>, org: u16, addr: i32, b: u8) -> Result<(), AsmError> {
    if addr < org as i32 {
        return Err(AsmError {
            line: 0,
            msg: format!("address {addr:04X}h is below the program base {org:04X}h"),
        });
    }
    if addr > 0xFFFF {
        return Err(AsmError {
            line: 0,
            msg: format!("address {addr:04X}h is outside the 64K address space"),
        });
    }
    let off = (addr - org as i32) as usize;
    if mem.len() <= off {
        mem.resize(off + 1, 0);
    }
    mem[off] = b;
    Ok(())
}

fn err(line: &lexer::Line, msg: &str) -> AsmError {
    AsmError {
        line: line.num,
        msg: msg.to_string(),
    }
}
