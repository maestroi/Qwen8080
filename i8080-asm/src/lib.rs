//! i8080-asm — two-pass assembler for the Intel-syntax 8080 subset
//! (ORG/EQU/DB/DW/DS/labels, `;` comments, numbers like 0FFH).
//!
//! SCAFFOLD STUB: interface defined, no behaviour yet; tests in tests/ are
//! red until implemented.

/// One assembly error: source line (1-based) and what is wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AsmError {
    pub line: usize,
    pub msg: String,
}

/// Assemble source text to a byte image starting at the source's ORG.
pub fn assemble(src: &str) -> Result<Vec<u8>, AsmError> {
    let _ = src;
    Ok(Vec::new())
}