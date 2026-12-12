//! i8080: the command-line front end.
//!
//! M3 wires the first real subcommand: `i8080 cpm <file.com>` loads a CP/M
//! program at 0100h, runs it on i8080-core's `CpmBus`/`run_cpm`, and prints
//! everything BDOS printed. A file that is not a .COM program — missing,
//! unreadable, empty, oversized, or with an extension other than .COM —
//! gives a one-line error and exit 1, never a panic. A valid .COM that runs
//! but prints nothing gets a one-line note on stderr instead of silent
//! success. `asm` assembles 8080 source into a binary (M7); `play` says
//! plainly it is not implemented yet; `--help` prints the same usage block
//! on stdout and exits 0. The usage block tells the truth about what works —
//! `cpm` and `asm` are the product today.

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
        // `--version` prints the Cargo.toml workspace version and exits 0 —
        // not the usage block with exit 1 (the unknown-command path).
        ["--version"] | ["-V"] => {
            println!("i8080 {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        ["cpm", path] => run_cpm_file(path),
        // Bare `cpm` is the edges rung's missing-argument case: exactly one
        // line on stderr, exit 1 — not the 4-line usage block (usage stays
        // available via --help and bare i8080).
        ["cpm"] => {
            eprintln!("i8080: cpm: missing file argument (see i8080 --help)");
            ExitCode::FAILURE
        }
        ["asm", rest @ ..] => run_asm(rest),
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
    s.push_str("  asm <file.asm> -o <out.bin>  assemble 8080 source\n");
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
    // A directory is a real path a user points at (the README names
    // `fixtures/` constantly), so it gets an error that names the real
    // problem — `is a directory` — instead of one that blames the file name.
    // Checked before the extension test, so even a directory named
    // `thing.com` says so.
    if std::fs::metadata(path).map(|m| m.is_dir()).unwrap_or(false) {
        return one_line_error(path, "is a directory");
    }
    // A .COM program is identified by its extension: anything else (a wrong
    // extension, no extension, or a garbage file like README.md) is not a
    // program to run, so it gets GOAL.md's invalid-file treatment — a
    // one-line error and exit 1 — instead of being executed. Any byte
    // sequence is valid 8080 code, so the extension is the only sound
    // discriminator; garbage under a .COM name still runs.
    let is_com = std::path::Path::new(path)
        .extension()
        .map(|ext| ext.eq_ignore_ascii_case("com"))
        .unwrap_or(false);
    if !is_com {
        return one_line_error(path, "not a .COM program (wrong file extension)");
    }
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
    // End the run on a line boundary: a program whose console output does
    // not end in a newline (TST8080 finishes with `CPU IS OPERATIONAL` and
    // none) would leave the shell prompt concatenated with its last line,
    // so the runner appends the one missing newline — never a second one,
    // and never one for a program that printed nothing (stdout stays empty
    // and the no-output note still fires).
    if !bus.out.is_empty() && bus.out.last() != Some(&b'\n') {
        if let Err(err) = out.write_all(b"\n") {
            return one_line_error(path, &format!("write error: {err}"));
        }
    }
    if bus.out.is_empty() {
        // The program ran to completion, so this is not a failure (exit 0);
        // but a silent exit looks like the runner did nothing, so say
        // plainly that the program ran and printed nothing. This is the
        // valid-.COM case (a non-.COM file never gets here); stderr, so
        // stdout stays pure program output.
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

/// `asm <file.asm> -o <out.bin>`: assemble 8080 source (Intel mnemonics)
/// into a binary at 0100h. Every failure path is a single line on stderr
/// and exit 1 — never a panic; success writes the bytes and exits 0. (M8
/// refines the error wording; M7 only needs the happy path plus honest
/// one-line errors.)
fn run_asm(args: &[&str]) -> ExitCode {
    // Parse: one input file plus `-o <out>`.
    let mut input: Option<&str> = None;
    let mut output: Option<&str> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i] {
            "-o" | "--output" => {
                if i + 1 >= args.len() {
                    return one_line_asm_error("missing output file after -o");
                }
                output = Some(args[i + 1]);
                i += 2;
            }
            other => {
                if input.is_some() {
                    return one_line_asm_error(&format!("unexpected argument '{other}'"));
                }
                input = Some(other);
                i += 1;
            }
        }
    }
    let (Some(input), Some(output)) = (input, output) else {
        return one_line_asm_error("usage: i8080 asm <file.asm> -o <out.bin>");
    };
    let source = match std::fs::read_to_string(input) {
        Ok(source) => source,
        Err(err) => {
            return one_line_asm_error(&format!("cannot read {input}: {err}"));
        }
    };
    // A .COM assembles at 0100h; the source's own ORG directive (if any)
    // overrides this, and TST8080.ASM carries `ORG 00100H`.
    let bytes = match i8080_asm::assemble(&source, 0x0100) {
        Ok(bytes) => bytes,
        Err(e) => {
            return one_line_asm_error(&format!("{input}: line {}: {}", e.line, e.msg));
        }
    };
    if let Err(err) = std::fs::write(output, &bytes) {
        return one_line_asm_error(&format!("cannot write {output}: {err}"));
    }
    ExitCode::SUCCESS
}

/// The one-line error every `asm` failure shares: `i8080: asm: <why>`, on
/// stderr, exit 1.
fn one_line_asm_error(why: &str) -> ExitCode {
    eprintln!("i8080: asm: {why}");
    ExitCode::FAILURE
}
