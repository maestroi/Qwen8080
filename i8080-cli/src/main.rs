use std::process::exit;

use i8080_cli::{dispatch, Action};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    exit(run(args));
}

fn run(args: Vec<String>) -> i32 {
    match dispatch(&args) {
        Action::Cpm { file } => {
            if file.is_empty() {
                eprintln!("i8080: cpm: missing .COM file");
                return 1;
            }
            match std::fs::read(&file) {
                Err(e) => {
                    eprintln!("i8080: cpm: cannot read {file}: {e}");
                    1
                }
                Ok(prog) => match i8080_cli::run_cpm(&prog, &mut std::io::stdout()) {
                    Err(e) => {
                        eprintln!("i8080: cpm: {e:?}");
                        1
                    }
                    Ok(_stats) => 0,
                },
            }
        }
        Action::Asm { src, out } => match i8080_cli::assemble_file(&src) {
            Err(e) => {
                eprintln!("i8080: asm: {src}:{}: {}", e.line, e.msg);
                1
            }
            Ok(_bytes) => {
                eprintln!(
                    "i8080: asm: writing {} lands in M7",
                    out.unwrap_or_else(|| "OUT".into())
                );
                1
            }
        },
        Action::Play => {
            eprintln!("i8080: play: not implemented yet (M8)");
            1
        }
        Action::Menu => {
            eprintln!("i8080: usage: i8080 cpm FILE | i8080 asm SRC -o OUT | i8080 play (menu lands in M8)");
            1
        }
    }
}
