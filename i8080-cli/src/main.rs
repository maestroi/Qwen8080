//! i8080: the command-line front end.
//!
//! M1 stands up the skeleton: the binary exists and prints usage. The real
//! subcommands land in later milestones: `cpm` (M3), `asm` (M7), the TUI list
//! and `play` (M9-M11), `--headless` (M12).

use std::process::ExitCode;

fn main() -> ExitCode {
    eprintln!("usage: i8080 <command>");
    eprintln!("  cpm <file.com>                run a CP/M program");
    eprintln!("  asm <file.asm> -o <out.bin>  assemble 8080 source");
    eprintln!("  play <game.bin>              play the game");
    eprintln!("(commands land in later milestones; see PLAN.md)");
    ExitCode::FAILURE
}
