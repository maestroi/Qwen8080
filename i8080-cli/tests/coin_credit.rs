//! Coin-link test (fix item, PLAN.md): pressing C must visibly change the
//! attract screen — the credit count is drawn where the coin takes effect —
//! and a coin-only headless phase must differ from the no-key attract frame
//! at the same frame count (so the diff isolates the coin, not the coin-line
//! blink phase). Screenshots are read back ONLY by the independent reader
//! checks/png.py, never by project code. Red before the fix: a coin no-op
//! leaves the two frames identical (diff 0).

use std::path::{Path, PathBuf};
use std::process::Command;

fn i8080(args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_i8080"))
        .args(args)
        .output()
        .expect("failed to run the i8080 binary");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn png(args: &[&str]) -> (bool, String) {
    let out = Command::new("python3")
        .arg("../checks/png.py")
        .args(args)
        .output()
        .expect("failed to run checks/png.py");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).trim().to_string(),
    )
}

/// The game ROM: the build's copy if present, else the committed source
/// assembled with the project's own assembler.
fn game_rom() -> Vec<u8> {
    match std::fs::read("../games/invaders.bin") {
        Ok(rom) => rom,
        Err(_) => {
            let src = std::fs::read_to_string("../games/invaders.asm")
                .expect("games/invaders.asm must be committed");
            i8080_asm::assemble(&src, 0x0000).expect("the game source assembles")
        }
    }
}

fn workdir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("coin_credit_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create workdir");
    dir
}

/// One real headless run; returns the screenshot path (asserts exit 0).
fn run_headless(dir: &Path, name: &str, frames: u64, keys: Option<&Path>) -> PathBuf {
    let rom_path = dir.join(format!("{name}.bin"));
    std::fs::write(&rom_path, game_rom()).expect("write game rom");
    let shot = dir.join(format!("{name}.png"));
    let mut args: Vec<String> = vec![
        "play".into(),
        "--headless".into(),
        "--frames".into(),
        frames.to_string(),
        "--screenshot".into(),
        shot.to_string_lossy().into_owned(),
    ];
    if let Some(k) = keys {
        args.push("--keys".into());
        args.push(k.to_string_lossy().into_owned());
    }
    args.push(rom_path.to_string_lossy().into_owned());
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let (ok, stderr) = i8080(&refs);
    assert!(ok, "headless run {name} must exit 0: {stderr}");
    assert!(shot.is_file(), "headless run {name} wrote no screenshot");
    shot
}

fn diff(a: &Path, b: &Path, region: Option<(&str, u64)>) -> u64 {
    let mut args = vec![
        "diff".to_string(),
        a.to_string_lossy().into_owned(),
        b.to_string_lossy().into_owned(),
    ];
    if let Some((r, n)) = region {
        args.push(format!("--{r}"));
        args.push(n.to_string());
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let (ok, out) = png(&refs);
    assert!(ok, "png.py diff failed: {out}");
    out.parse().expect("png.py diff prints a count")
}

#[test]
fn coin_only_frame_differs_from_no_key_attract() {
    let dir = workdir("coin");
    let keys = dir.join("coin.txt");
    std::fs::write(&keys, "30 coin press\n").expect("write keys file");
    let c1 = run_headless(&dir, "c1", 45, Some(&keys));
    let c0 = run_headless(&dir, "c0", 45, None);
    let d = diff(&c1, &c0, None);
    assert!(
        d > 0,
        "a coin press changed nothing on the attract screen (diff {d})"
    );
}

#[test]
fn coin_change_is_the_credit_line_not_blink_noise() {
    // The credit count is drawn below STARTMSG (display rows 50-56 -> pixel
    // rows 200-228, inside the bottom 64). Both runs share the same frame
    // count, so the coin-line blink (display row 34 -> pixel rows 136-164,
    // outside the bottom 64) is identical and cannot pollute this band: any
    // bottom-band diff is the credit count, not blink noise.
    let dir = workdir("band");
    let keys = dir.join("coin.txt");
    std::fs::write(&keys, "30 coin press\n").expect("write keys file");
    let c1 = run_headless(&dir, "c1", 45, Some(&keys));
    let c0 = run_headless(&dir, "c0", 45, None);
    let d_bottom = diff(&c1, &c0, Some(("bottom", 64)));
    assert!(
        d_bottom > 0,
        "the coin's effect is not in the bottom band where the credit count is drawn (bottom-64 diff {d_bottom})"
    );
}
