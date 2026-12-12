//! M12 integration tests: headless proof without a terminal. The milestone's
//! real check is ./checks/m12.sh; these pin the product contract of GOAL.md
//! success 7: `play --headless --frames N --screenshot out.png [--keys
//! keys.txt] <game>` runs N machine frames, applies the scripted key events
//! ("<frame> <key> <press|release>" per line), and writes the final picture
//! as a 224x256 PNG. Screenshots are read back ONLY by the independent
//! reader checks/png.py (stdlib python) — never by this project's code — and
//! the outcome chain shows up as pixel diffs between phases: start changes
//! the screen, a scripted move key moves the ship in the bottom region, and
//! firing changes the top (score/enemy) region.

use std::path::{Path, PathBuf};
use std::process::Command;

fn i8080(args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_i8080"))
        .args(args)
        .output()
        .expect("failed to run the i8080 binary");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// The independent PNG reader: `python3 ../checks/png.py ...` (CWD = crate).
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
/// assembled with the project's own assembler (same source m10_machine uses).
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
    let dir = std::env::temp_dir().join(format!("m12_headless_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create workdir");
    dir
}

fn keys_file(dir: &Path, name: &str, lines: &[&str]) -> PathBuf {
    let p = dir.join(format!("{name}.txt"));
    std::fs::write(&p, format!("{}\n", lines.join("\n"))).expect("write keys file");
    p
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
    let (ok, _stdout, stderr) = i8080(&refs);
    assert!(ok, "headless run {name} must exit 0: {stderr}");
    assert!(shot.is_file(), "headless run {name} wrote no screenshot");
    shot
}

/// Pixel-diff count between two screenshots via the independent reader.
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
fn headless_writes_a_readable_224x256_png() {
    let dir = workdir("png");
    let shot = run_headless(&dir, "base", 60, None);
    let (ok, out) = png(&["info", shot.to_str().expect("utf8 path")]);
    assert!(ok, "checks/png.py cannot read the screenshot: {out}");
    assert_eq!(
        out, "224x256",
        "the picture is 224 wide x 256 tall (GOAL.md)"
    );
}

#[test]
fn the_same_script_is_deterministic() {
    let dir = workdir("determinism");
    let keys = keys_file(&dir, "k", &["30 coin press", "60 start press"]);
    let a = run_headless(&dir, "run-a", 240, Some(&keys));
    let b = run_headless(&dir, "run-b", 240, Some(&keys));
    assert_eq!(
        diff(&a, &b, None),
        0,
        "the same frames + keys must give the same picture"
    );
}

#[test]
fn coin_and_start_change_the_screen() {
    let dir = workdir("start");
    let attract = run_headless(&dir, "attract", 120, None);
    let keys = keys_file(&dir, "k", &["30 coin press", "60 start press"]);
    let playing = run_headless(&dir, "playing", 240, Some(&keys));
    assert!(
        diff(&attract, &playing, None) > 0,
        "coin+start must leave the attract screen"
    );
}

#[test]
fn a_scripted_move_key_moves_the_ship_in_the_bottom_region() {
    let dir = workdir("move");
    // Both runs are in play at frame 400 (a stationary ship is bombed to
    // game over between ~450 and ~580 frames), so the bottom-region diff is
    // the ship's scripted one-cell left step, not a screen-state change.
    let keys0 = keys_file(&dir, "k0", &["30 coin press", "60 start press"]);
    let still = run_headless(&dir, "still", 400, Some(&keys0));
    let keys1 = keys_file(
        &dir,
        "k1",
        &[
            "30 coin press",
            "60 start press",
            "120 left press",
            "150 left release",
        ],
    );
    let moved = run_headless(&dir, "moved", 400, Some(&keys1));
    assert!(
        diff(&still, &moved, Some(("bottom", 64))) > 0,
        "a left tap must move the ship (bottom 64 px unchanged)"
    );
}

#[test]
fn firing_changes_the_top_score_enemy_region() {
    let dir = workdir("fire");
    // The burst (every 60 frames from 200) lands a hit by frame 450: the
    // score digits in the top region change while both runs are in play.
    let keys0 = keys_file(&dir, "k0", &["30 coin press", "60 start press"]);
    let quiet = run_headless(&dir, "quiet", 450, Some(&keys0));
    let mut lines: Vec<String> = vec!["30 coin press".into(), "60 start press".into()];
    for n in [200u64, 260, 320, 380, 440] {
        lines.push(format!("{n} fire press"));
        lines.push(format!("{} fire release", n + 30));
    }
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    let keys1 = keys_file(&dir, "k1", &lines);
    let firing = run_headless(&dir, "firing", 450, Some(&keys1));
    assert!(
        diff(&quiet, &firing, Some(("top", 48))) > 0,
        "firing must change the top (score/enemy) region"
    );
}

#[test]
fn the_game_ends_and_returns_to_a_different_screen() {
    let dir = workdir("gameover");
    let keys = keys_file(
        &dir,
        "k",
        &[
            "30 coin press",
            "60 start press",
            "120 left press",
            "150 left release",
            "200 fire press",
            "230 fire release",
            "260 fire press",
            "290 fire release",
            "320 fire press",
            "350 fire release",
            "380 fire press",
            "410 fire release",
            "440 fire press",
            "470 fire release",
        ],
    );
    let field = run_headless(&dir, "field", 450, Some(&keys));
    let over = run_headless(&dir, "over", 1500, Some(&keys));
    assert!(
        diff(&field, &over, None) > 0,
        "the game must end and return to a screen that differs from mid-game"
    );
}

#[test]
fn a_bad_keys_line_is_a_one_line_error_naming_file_and_line() {
    let dir = workdir("badkeys");
    let keys = keys_file(&dir, "k", &["30 coin press", "this is not an event"]);
    let (ok, _stdout, stderr) = i8080(&[
        "play",
        "--headless",
        "--frames",
        "60",
        "--screenshot",
        dir.join("out.png").to_str().expect("utf8"),
        "--keys",
        keys.to_str().expect("utf8"),
        "../games/invaders.bin",
    ]);
    assert!(!ok, "a bad keys.txt must exit non-zero");
    assert_eq!(stderr.lines().count(), 1, "exactly one line: {stderr}");
    assert!(stderr.contains("k.txt"), "names the keys file: {stderr}");
    assert!(stderr.contains("line 2"), "names the bad line: {stderr}");
}

#[test]
fn headless_without_frames_or_screenshot_is_a_one_line_error() {
    let (ok, _stdout, stderr) = i8080(&["play", "--headless", "../games/invaders.bin"]);
    assert!(!ok, "--headless needs --frames and --screenshot");
    assert_eq!(stderr.lines().count(), 1, "exactly one line: {stderr}");
    assert!(stderr.contains("frames"), "names what is missing: {stderr}");
}
