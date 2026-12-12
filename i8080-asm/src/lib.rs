//! i8080-asm — assembler for Intel-syntax 8080 source. Zero I/O, zero
//! external crates (see ARCHITECTURE.md). M1a skeleton: `assemble` is the
//! published entry point and empty input fails cleanly; ORG/EQU/DB/DW/DS,
//! labels and the mnemonic table land in M7.

/// An assembler error: the 1-based source `line` and the reason `msg`.
#[derive(Debug)]
pub struct AsmError {
    pub line: usize,
    pub msg: String,
}

/// Assemble `src` into its byte image (starting at the lowest ORG).
///
/// M1a skeleton: nothing assembles yet (M7). Empty or blank input is a clean
/// error; any other input reports that the assembler is not implemented.
pub fn assemble(src: &str) -> Result<Vec<u8>, AsmError> {
    if src.trim().is_empty() {
        return Err(AsmError {
            line: 1,
            msg: "empty source".to_string(),
        });
    }
    Err(AsmError {
        line: 1,
        msg: "assembler not implemented yet (M7)".to_string(),
    })
}
