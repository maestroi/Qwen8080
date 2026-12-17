//! `play --cpu z80`: the Space Invaders machine runs on the Z80 core with the
//! same `--cpu` contract as `cpm`/`boot` (unknown value = one-line error
//! naming both values, exit 1; missing value = one line, exit 1), and the
//! headless proof runs on either core. The Z80 core executes 8080 code
//! unchanged, so invaders.bin plays on both; the coin+start diff proves the
//! machine really runs on the Z80, not just exits 0. Screenshots are read
//! back only by checks/png.py (the independent reader, as m12_headless).

use std::path::{Path, PathBuf};
use std::process::Command;

fn i8080(args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_i8080"))
        .args(args)
        .output()
        .expect("failed to run the i8080 binary");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// The game ROM: the build's copy if present, else the committed source
/// assembled with the project's own assembler (same source m12_headless uses).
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
    let dir = std::env::temp_dir().join(format!("play_z80_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create workdir");
    dir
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

/// One headless run on the given core; asserts exit 0 and returns the shot.
fn headless(dir: &Path, name: &str, cpu: &str, frames: u64, keys: Option<&Path>) -> PathBuf {
    let rom_path = dir.join(format!("{name}.bin"));
    std::fs::write(&rom_path, game_rom()).expect("write game rom");
    let shot = dir.join(format!("{name}.png"));
    let mut args: Vec<String> = vec![
        "play".into(),
        "--headless".into(),
        "--cpu".into(),
        cpu.into(),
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
    let (rc, _stdout, stderr) = i8080(&refs);
    assert_eq!(rc, 0, "headless {name} on {cpu} must exit 0: {stderr}");
    assert!(shot.is_file(), "headless {name} wrote no screenshot");
    shot
}

fn keys_file(dir: &Path, lines: &[&str]) -> PathBuf {
    let p = dir.join("k.txt");
    std::fs::write(&p, format!("{}\n", lines.join("\n"))).expect("write keys file");
    p
}

#[test]
fn unknown_cpu_value_is_one_line_error_exit_1() {
    // The cpm/boot contract, on `play`: the flag error wins, is exactly one
    // line, and names 8080 before z80.
    let (rc, out, err) = i8080(&["play", "--cpu", "ppc", "../games/invaders.bin"]);
    assert_eq!(rc, 1, "unknown --cpu must exit 1 (stdout: {out})");
    let combined = format!("{out}{err}");
    assert_eq!(
        combined.lines().count(),
        1,
        "exactly one line: {combined:?}"
    );
    let (a, b) = (combined.find("8080"), combined.find("z80"));
    assert!(
        matches!((a, b), (Some(x), Some(y)) if x < y),
        "one line must name 8080 before z80: {combined}"
    );
}

#[test]
fn cpu_flag_needs_a_value() {
    let (rc, _out, err) = i8080(&["play", "--cpu", "../games/invaders.bin"]);
    assert_eq!(rc, 1, "--cpu without a value must exit 1");
    assert_eq!(err.lines().count(), 1, "exactly one line: {err}");
    assert!(err.contains("--cpu"), "names the flag: {err}");
}

#[test]
fn headless_z80_run_writes_a_readable_224x256_png() {
    let dir = workdir("png");
    let shot = headless(&dir, "z80", "z80", 60, None);
    let (ok, out) = png(&["info", shot.to_str().expect("utf8 path")]);
    assert!(ok, "checks/png.py cannot read the screenshot: {out}");
    assert_eq!(out, "224x256", "the picture is 224x256 (GOAL.md)");
}

#[test]
fn headless_8080_explicit_still_runs() {
    let dir = workdir("i8080");
    let shot = headless(&dir, "i8080", "8080", 60, None);
    assert!(shot.is_file());
}

#[test]
fn interactive_play_parses_flags_and_asks_for_a_terminal() {
    // Regression: the interactive path matched the RAW args, so any flag
    // ("play --cpu z80 game.bin") was read as "expected one game file".
    // With the flag parsed, a piped stdin must report the terminal
    // requirement, naming the game file — one line, exit 1.
    let (rc, _out, err) = i8080(&["play", "--cpu", "z80", "../games/invaders.bin"]);
    assert_eq!(rc, 1, "a non-terminal play must exit 1");
    assert_eq!(err.lines().count(), 1, "exactly one line: {err}");
    assert!(err.contains("needs a terminal"), "names the cause: {err}");
    assert!(err.contains("invaders.bin"), "names the game file: {err}");
}

#[test]
fn the_z80_core_really_plays_the_game() {
    // coin+start must leave the attract screen on the Z80 core too — the
    // machine runs, not just the flag parses.
    let dir = workdir("play");
    let attract = headless(&dir, "attract", "z80", 120, None);
    let keys = keys_file(&dir, &["30 coin press", "60 start press"]);
    let playing = headless(&dir, "playing", "z80", 240, Some(&keys));
    let (ok, out) = png(&[
        "diff",
        attract.to_str().expect("utf8"),
        playing.to_str().expect("utf8"),
    ]);
    assert!(ok, "png.py diff failed: {out}");
    assert!(
        out.parse::<u64>().expect("a count") > 0,
        "coin+start must change the screen on the Z80 core"
    );
}
