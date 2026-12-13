//! i8080-asm: a two-pass assembler for 8080 source (Intel mnemonics).
//!
//! M2 extends the syntax to Digital Research source as written: `!`
//! statement separators, IF/ELSE/ENDIF over true/false equates (true =
//! the expression's LSB is set, as AS6MAIN's SIF tests), the DR
//! operators NOT/AND/OR/SHL/SHR/MOD, `$` (the location counter), TITLE,
//! a label alone on a line followed only by a comment, upper or lower
//! case, and a source that ends at the first Ctrl-Z. M3 adds the two
//! directives OS3BDOS.ASM needs to build the CP/M 2.2 system: `SET`
//! (EQU-like, deferred so `bootf set bios+3*0` resolves the BIOS
//! address defined at the end of the module) and the `DS WORD` /
//! `DS BYTE` keyword sizes.
//!
//! Two passes, because TST8080 forward-references (`STACK EQU
//! TEMPP+256`, `DW BOT` before `BOT:`):
//!
//! 1. pass one walks every line to collect address labels and advance the
//!    location counter (DB/DW/DS sizes and instruction lengths need no
//!    symbol values);
//! 2. EQU value symbols are then evaluated (labels all known), and pass
//!    two emits bytes with every expression resolvable — walking
//!    conditionals, so IF-false regions emit nothing and do not advance
//!    the counter.
//!
//! The bytes are the ground truth: `tests/m7_tst8080.rs` compares the
//! assembled TST8080.ASM against the reference TST8080.COM and
//! TST8080.PRN, `tests/cpm02.rs` adds DUMP.ASM vs DUMP.COM and the DR
//! syntax rules, and every opcode in `opcode.rs` was checked against the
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
/// The source ends at the first Ctrl-Z, as a CP/M text file does.
pub fn assemble(source: &str, org: u16) -> Result<Vec<u8>, AsmError> {
    // CP/M text files end at the first Ctrl-Z (EOF, 1AH); anything after
    // it is not source.
    let source = match source.find('\u{1A}') {
        Some(i) => &source[..i],
        None => source,
    };
    let lines = parse(source)?;

    // ---- pass one: labels and the location counter.
    let mut symbols: HashMap<String, i32> = HashMap::new();
    let mut lc: i32 = org as i32;
    // EQU/SET lines evaluate eagerly in pass one; the ones that
    // reference a label or symbol defined later (`STACK EQU
    // TEMPP+256`) are deferred. The counter at the line rides along
    // so `$` in the expression means that line.
    let mut eques: Vec<(usize, String, String, i32)> = Vec::new(); // (line, label, expr, $)
    let mut ended = false;
    for line in &lines {
        if ended {
            break;
        }
        if let Some(lbl) = &line.label {
            if line.mn != "EQU" && line.mn != "SET" {
                symbols.entry(lbl.clone()).or_insert(lc);
            }
        }
        match line.mn.as_str() {
            // Label-only lines and conditionals carry no code; the
            // pass-one walk is unconditional (labels everywhere).
            "" | "IF" | "ELSE" | "ENDIF" | "TITLE" => {}
            "ORG" => lc = eval_line(line, &symbols, lc)?,
            "EQU" | "SET" => {
                // Evaluate eagerly when the expression uses only what
                // is already known — DS counts need that (`ds ssize*2`
                // with `ssize equ 24` above). Defer when it references
                // a label or symbol defined later (`STACK EQU
                // TEMPP+256`, TST8080's forward references); the
                // deferred pass runs after every label is known.
                let rhs = line.ops.join(",");
                let name = line.label.clone().unwrap_or_default();
                match expr::eval(
                    &rhs,
                    &|n| expr::reserved(n).or_else(|| symbols.get(n).copied()),
                    lc,
                ) {
                    Ok(v) => {
                        symbols.insert(name, v);
                    }
                    Err(_) => eques.push((line.num, name, rhs, lc)),
                }
            }
            "DB" => lc += db_size(&line.ops)? as i32,
            "DW" => lc += 2 * line.ops.len() as i32,
            "DS" => lc += ds_count(line, &symbols, lc)?,
            "END" => ended = true,
            _ => lc += opcode::size(&line.mn).ok_or_else(|| err(line, "unknown mnemonic"))? as i32,
        }
    }
    // Evaluate the EQU symbols now that every label is known, in
    // definition order so a later EQU may use an earlier one.
    for (num, name, rhs, dollar) in &eques {
        let value = expr::eval(
            rhs,
            &|n| expr::reserved(n).or_else(|| symbols.get(n).copied()),
            *dollar,
        )
        .map_err(|e| AsmError { line: *num, msg: e })?;
        symbols.insert(name.clone(), value);
    }

    // ---- pass two: emit bytes, walking conditionals.
    let mut mem: Vec<u8> = Vec::new();
    let mut lc: i32 = org as i32;
    let mut ended = false;
    // One frame per open IF: (line, some branch taken, this branch active).
    let mut cond: Vec<(usize, bool, bool)> = Vec::new();
    for line in &lines {
        match line.mn.as_str() {
            "IF" => {
                let v = eval_line(line, &symbols, lc)?;
                // AS6MAIN's SIF: `MOV A,L / RAR / JC` — true iff the LSB.
                let t = (v & 1) != 0;
                cond.push((line.num, t, t));
                continue;
            }
            "ELSE" => {
                let Some((_, taken, active)) = cond.last_mut() else {
                    return Err(err(line, "ELSE without IF"));
                };
                *active = if *taken {
                    false
                } else {
                    *taken = true;
                    true
                };
                continue;
            }
            "ENDIF" => {
                if cond.pop().is_none() {
                    return Err(err(line, "ENDIF without IF"));
                }
                continue;
            }
            _ => {}
        }
        if ended {
            break;
        }
        // Emit only while every open IF branch is active — a nested IF
        // inside an IF-false region stays skipped whatever it tests.
        if !cond.iter().all(|&(_, _, a)| a) {
            continue;
        }
        match line.mn.as_str() {
            "" | "TITLE" => {} // label-only lines and listing-only TITLE emit nothing
            "ORG" => lc = eval_line(line, &symbols, lc)?,
            "EQU" | "SET" => {} // value already in `symbols`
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
                            let v = eval_str(op, &symbols, line.num, lc)?;
                            emit(&mut mem, org, lc, v as u8)?;
                            lc += 1;
                        }
                    }
                }
            }
            "DW" => {
                for op in &line.ops {
                    let v = eval_str(op, &symbols, line.num, lc)? as u16;
                    emit(&mut mem, org, lc, v as u8)?;
                    lc += 1;
                    emit(&mut mem, org, lc, (v >> 8) as u8)?;
                    lc += 1;
                }
            }
            "DS" => {
                let n = ds_count(line, &symbols, lc)?;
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
                    eval_str(s, &symbols, line.num, lc).map_err(|e| e.msg)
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
    if let Some((num, _, _)) = cond.last() {
        return Err(AsmError {
            line: *num,
            msg: "IF without ENDIF".into(),
        });
    }
    Ok(mem)
}

/// Parse every source line (splitting `!` statements), reporting the
/// first syntax error.
fn parse(source: &str) -> Result<Vec<lexer::Line>, AsmError> {
    let mut lines = Vec::new();
    for (i, raw) in source.lines().enumerate() {
        match lexer::parse_statements(i + 1, raw) {
            Ok(mut stmts) => lines.append(&mut stmts),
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

/// Evaluate a line's first operand (ORG / DS / IF / single-value DB item).
fn eval_line(
    line: &lexer::Line,
    symbols: &HashMap<String, i32>,
    dollar: i32,
) -> Result<i32, AsmError> {
    let src = line
        .ops
        .first()
        .ok_or_else(|| err(line, "missing operand"))?;
    eval_str(src, symbols, line.num, dollar)
}

/// A DS count: the DRI keywords `word` (2 bytes) and `byte` (1 byte) —
/// OS3BDOS.ASM sizes its variables with them — else the expression.
fn ds_count(
    line: &lexer::Line,
    symbols: &HashMap<String, i32>,
    dollar: i32,
) -> Result<i32, AsmError> {
    if let Some(op) = line.ops.first() {
        match op.to_ascii_uppercase().as_str() {
            "WORD" => return Ok(2),
            "BYTE" => return Ok(1),
            _ => {}
        }
    }
    eval_line(line, symbols, dollar)
}

/// Evaluate one expression string against `symbols`.
fn eval_str(
    src: &str,
    symbols: &HashMap<String, i32>,
    num: usize,
    dollar: i32,
) -> Result<i32, AsmError> {
    expr::eval(
        src,
        &|n| expr::reserved(n).or_else(|| symbols.get(n).copied()),
        dollar,
    )
    .map_err(|e| AsmError { line: num, msg: e })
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
