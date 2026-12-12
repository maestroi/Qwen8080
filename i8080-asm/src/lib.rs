//! i8080-asm: two-pass assembler for 8080 source (Intel mnemonics).
//!
//! M1 stands up the skeleton: the API exists and empty programs assemble.
//! The real two-pass assembler (built group by group against TST8080.PRN)
//! lands in M7.

/// An assembler error: which source line, and what is wrong with it.
#[derive(Debug, PartialEq, Eq)]
pub struct AsmError {
    /// 1-based source line number.
    pub line: usize,
    /// What is wrong, in one line.
    pub msg: String,
}

/// Assemble `source` for memory starting at `org`.
pub fn assemble(source: &str, _org: u16) -> Result<Vec<u8>, AsmError> {
    if source.trim().is_empty() {
        Ok(Vec::new())
    } else {
        Err(AsmError {
            line: 1,
            msg: "assembler not implemented yet (lands in M7)".to_string(),
        })
    }
}
