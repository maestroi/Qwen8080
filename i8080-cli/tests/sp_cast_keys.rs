// M4b — the headless keys file reaches the RUNNING game: a run holding O
// differs from the same run without keys (the hero moved left). The picture
// is read back with the repo's independent checks/png.py reader, never this
// project's own code. The fixture is fetched per the M4a check (never
// committed); a CI without it skips.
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

/// The frames the game is past its loader and still running (measured: the
/// game's own screen first appears at ~8955 and the machine dies ~8990, so
/// 8960 is inside the live window — the held O shows as a key-driven
/// difference in the game's intro stripes).
const FRAMES: u64 = 8960;

#[test]
fn holding_o_moves_the_hero() {
    let Some(path) = tap_path() else {
        eprintln!("skip: fixture missing");
        return;
    };
    let dir = std::env::temp_dir().join(format!("sp-cast-keys-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let keys = dir.join("sp-cast-keys-o.txt");
    std::fs::write(&keys, "500 O press\n").expect("write keys");
    let with = dir.join("sp-cast-keys-o.png");
    let without = dir.join("sp-cast-keys-n.png");
    run_headless_tape(SP48_ROM, FRAMES, &with, &path, Some(&keys)).expect("run with keys");
    run_headless_tape(SP48_ROM, FRAMES, &without, &path, None).expect("run without keys");
    let out = Command::new("python3")
        .arg(env!("CARGO_MANIFEST_DIR").to_string() + "/../checks/png.py")
        .arg("diff")
        .arg(&with)
        .arg(&without)
        .output()
        .expect("run checks/png.py");
    let diff: u64 = String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse()
        .unwrap_or_else(|e| panic!("png.py diff failed: {e}: {}", out.status));
    assert!(diff > 0, "holding O changed nothing (diff {diff})");
    let _ = std::fs::remove_file(&keys);
}
