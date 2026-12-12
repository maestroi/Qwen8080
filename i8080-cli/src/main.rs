//! i8080: the command-line front end.
//!
//! M3 wires the first real subcommand: `i8080 cpm <file.com>` loads a CP/M
//! program at 0100h, runs it on i8080-core's `CpmBus`/`run_cpm`, and prints
//! everything BDOS printed. A missing, unreadable, empty or oversized file
//! gives a one-line error and exit 1 — never a panic. The other subcommands
//! (`asm`, `play`, the TUI) land in later milestones.

use std::io::Write;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        [] => usage(),
        ["cpm", path] => run_cpm_file(path),
        _ => usage(),
    }
}

/// The M1 usage block: printed for no arguments and for commands that do not
/// exist yet. Exit 1 (the bare-binary contract from the skeleton test).
fn usage() -> ExitCode {
    eprintln!("usage: i8080 <command>");
    eprintln!("  cpm <file.com>                run a CP/M program");
    eprintln!("  asm <file.asm> -o <out.bin>  assemble 8080 source");
    eprintln!("  play <game.bin>              play the game");
    eprintln!("(commands land in later milestones; see PLAN.md)");
    ExitCode::FAILURE
}

/// `cpm <file.com>`: run one CP/M program. Every failure path is a single
/// line on stderr and exit 1; a successful run prints the program's BDOS
/// output and exits 0.
fn run_cpm_file(path: &str) -> ExitCode {
    let code = match std::fs::read(path) {
        Ok(code) => code,
        Err(err) => return one_line_error(path, &format!("cannot read: {err}")),
    };
    if code.is_empty() {
        return one_line_error(path, "file is empty");
    }
    // A .COM loads at 0100h; anything bigger would overflow the 64K image
    // (and trip CpmBus::load's assert), so reject it here instead.
    if code.len() > 0xFF00 {
        return one_line_error(path, "file is too large to load at 0100h");
    }
    let mut bus = i8080_core::CpmBus::default();
    bus.load(&code);
    let mut cpu = i8080_core::Cpu::new();
    i8080_core::run_cpm(&mut cpu, &mut bus);
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    if let Err(err) = out.write_all(&bus.out) {
        return one_line_error(path, &format!("write error: {err}"));
    }
    ExitCode::SUCCESS
}

/// The one-line error every `cpm` failure shares: `i8080: cpm: <path>: <why>`,
/// on stderr, exit 1.
fn one_line_error(path: &str, why: &str) -> ExitCode {
    eprintln!("i8080: cpm: {path}: {why}");
    ExitCode::FAILURE
}
