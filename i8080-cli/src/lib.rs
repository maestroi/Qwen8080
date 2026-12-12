//! i8080-cli — the `i8080` binary and all frontends. The only crate that does
//! I/O (see ARCHITECTURE.md). M1a skeleton: argument dispatch is real; the
//! CP/M runner (M2), assembler frontend (M7) and TUI/`play` (M8+) are stubs
//! that fail cleanly.

use std::io::Write;

/// What the user asked for, parsed from the command line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// `i8080 cpm FILE` — run a .COM program at 0100h.
    Cpm { file: String },
    /// `i8080 asm SRC -o OUT` — assemble a source file.
    Asm { src: String, out: Option<String> },
    /// `i8080 play [...]` — run the Invaders machine.
    Play,
    /// No (or unrecognised) arguments: the TUI menu (M8+).
    Menu,
}

/// Parse CLI arguments into an [`Action`]. First argument selects the
/// frontend; `cpm` takes a file, `asm` takes a source and an optional `-o`
/// output; anything else (including no arguments) falls through to the menu.
pub fn dispatch(args: &[String]) -> Action {
    match args.first().map(String::as_str) {
        Some("cpm") => Action::Cpm {
            file: args.get(1).cloned().unwrap_or_default(),
        },
        Some("asm") => {
            let mut src: Option<String> = None;
            let mut out: Option<String> = None;
            let rest = &args[1..];
            let mut i = 0;
            while i < rest.len() {
                if rest[i] == "-o" && i + 1 < rest.len() {
                    out = Some(rest[i + 1].clone());
                    i += 1;
                } else if src.is_none() {
                    src = Some(rest[i].clone());
                }
                i += 1;
            }
            Action::Asm {
                src: src.unwrap_or_default(),
                out,
            }
        }
        Some("play") => Action::Play,
        _ => Action::Menu,
    }
}

/// Run statistics (instructions/cycles); real counters land in M2.
pub struct Stats;

/// Why a CP/M run failed.
#[derive(Debug)]
pub enum CpmError {
    Io(std::io::Error),
    NotImplemented,
}

/// Load `prog` at 0100h and run it against BDOS 0/2/9, writing console output
/// to `out`. M1a skeleton: not implemented (M2); fails cleanly.
pub fn run_cpm(_prog: &[u8], _out: &mut dyn Write) -> Result<Stats, CpmError> {
    // M2 plugs in here: build an i8080_core::Invaders machine, load `prog` at
    // 0100h, run a Cpu over it under BDOS 0/2/9. The skeleton constructs the
    // machine and stops.
    let _machine = i8080_core::Invaders::new();
    let _cpu = i8080_core::Cpu::new();
    Err(CpmError::NotImplemented)
}

/// Read and assemble a source file: the I/O half of the `asm` frontend.
/// M7 lands the real assembler behind it.
pub fn assemble_file(path: &str) -> Result<Vec<u8>, i8080_asm::AsmError> {
    match std::fs::read_to_string(path) {
        Err(e) => Err(i8080_asm::AsmError {
            line: 0,
            msg: format!("cannot read {path}: {e}"),
        }),
        Ok(src) => i8080_asm::assemble(&src),
    }
}
