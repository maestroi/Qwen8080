//! M4a — the ROM's own loader decodes Castaway's tape past its first pair: the
//! run shows no `R Tape loading error` (the program's `LOAD "" CODE` and the
//! code loader's own LOADs all land). Read back with the repo's independent
//! `checks/text.py` reader, never this project's own code. The fixture is
//! fetched per the M4a check (never committed); a CI without it skips.
use i8080_cli::spectrum::{run_headless_tape, SP48_ROM};
use std::path::PathBuf;
use std::process::Command;

fn tap_path() -> Option<PathBuf> {
    let p =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fixtures/castaway/castaway/castawy.tap");
    if p.exists() {
        Some(p)
    } else {
        None
    }
}

#[test]
fn loader_decodes_castaway_past_the_first_pair() {
    let Some(path) = tap_path() else {
        eprintln!("skip: fixture missing");
        return;
    };
    let shot = std::env::temp_dir().join(format!("sp-cast-feed-test.png-{}", std::process::id()));
    run_headless_tape(SP48_ROM, 700, &shot, &path, None).expect("run");
    let out = Command::new("python3")
        .arg(env!("CARGO_MANIFEST_DIR").to_string() + "/../checks/text.py")
        .arg(&shot)
        .output()
        .expect("run checks/text.py");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        !text.contains("Tape loading error"),
        "the ROM reported a tape error; screen:\n{text}"
    );
}
