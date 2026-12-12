//! i8080: the command-line front end.
//!
//! M3 wires the first real subcommand: `i8080 cpm <file.com>` loads a CP/M
//! program at 0100h, runs it on i8080-core's `CpmBus`/`run_cpm`, and prints
//! everything BDOS printed. A missing, unreadable, empty or oversized file
//! gives a one-line error and exit 1 — never a panic. A program that runs
//! but prints nothing (e.g. a wrong file passed as the .COM) gets a one-line
//! note on stderr instead of silent success. `asm` and `play` say
//! plainly they are not implemented yet; `--help` prints the same usage block
//! on stdout and exits 0. The usage block tells the truth about what works —
//! `cpm` is the product today.

use std::io::Write;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        [] => usage(),
        ["--help"] | ["-h"] => {
            print!("{}", usage_text());
            ExitCode::SUCCESS
        }
        ["cpm", path] => run_cpm_file(path),
        ["asm", ..] => not_implemented("asm"),
        ["play", ..] => not_implemented("play"),
        _ => usage(),
    }
}

/// The usage block as text: printed on stdout for `--help` (exit 0) and on
/// stderr for the no-argument / unknown-command paths (exit 1). It tells the
/// truth about what works — `cpm` runs CP/M programs today; `asm` and `play`
/// are plainly marked not implemented yet.
fn usage_text() -> String {
    let mut s = String::new();
    s.push_str("usage: i8080 <command>\n");
    s.push_str("  cpm <file.com>                run a CP/M program\n");
    s.push_str("  asm <file.asm> -o <out.bin>  assemble 8080 source (not implemented yet)\n");
    s.push_str("  play <game.bin>              play the game (not implemented yet)\n");
    s
}

/// Print the usage block on stderr and exit 1 (the no-arguments / unknown-
/// command contract).
fn usage() -> ExitCode {
    eprint!("{}", usage_text());
    ExitCode::FAILURE
}

/// A subcommand that exists in the usage block but has no implementation yet:
/// one plain line on stderr saying so, exit 1.
fn not_implemented(cmd: &str) -> ExitCode {
    eprintln!("i8080: {cmd} is not implemented yet");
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
    if bus.out.is_empty() {
        // The program ran to completion, so this is not a failure (exit 0);
        // but a silent exit looks like the runner did nothing (e.g. a wrong
        // file was passed), so say plainly that it ran and printed nothing.
        // stderr, so stdout stays pure program output.
        eprintln!("i8080: cpm: {path}: ran but produced no console output");
    }
    ExitCode::SUCCESS
}

/// The one-line error every `cpm` failure shares: `i8080: cpm: <path>: <why>`,
/// on stderr, exit 1.
fn one_line_error(path: &str, why: &str) -> ExitCode {
    eprintln!("i8080: cpm: {path}: {why}");
    ExitCode::FAILURE
}
