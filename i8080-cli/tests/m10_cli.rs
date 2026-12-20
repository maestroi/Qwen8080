//! M10 integration tests: the CLI surface of `play`. The real check for M10
//! is the [ux] play in a terminal; these pin the non-terminal contracts:
//! `play` is implemented (no more "not implemented yet"), a missing game file
//! is a one-line stderr error with exit 1, and `play` on a non-terminal says
//! so in one line (M12 adds the explicit --headless mode).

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

#[test]
fn play_without_a_file_is_a_one_line_error() {
    let (ok, _stdout, stderr) = i8080(&["play"]);
    assert!(!ok, "bare play must not succeed");
    assert_eq!(stderr.lines().count(), 1, "exactly one line: {stderr}");
    assert!(
        !stderr.contains("not implemented"),
        "play is implemented in M10: {stderr}"
    );
}

#[test]
fn play_missing_game_is_a_one_line_error_naming_the_file() {
    let missing = "/tmp/opencode/definitely-not-here-m10.bin";
    let (ok, _stdout, stderr) = i8080(&["play", missing]);
    assert!(!ok, "a missing game must exit non-zero");
    assert_eq!(stderr.lines().count(), 1, "exactly one line: {stderr}");
    assert!(stderr.contains("definitely-not-here-m10.bin"), "{stderr}");
    assert!(
        !stderr.contains("not implemented"),
        "play is implemented in M10: {stderr}"
    );
}

#[test]
fn play_on_a_non_terminal_says_so_in_one_line() {
    // Integration tests run with piped stdio. A full-screen picture needs a
    // terminal; the product must not hang or crash, just say so (M12 adds
    // --headless for terminal-free proof).
    // A scratch path that exists everywhere (CI runners have no
    // /tmp/opencode): the system temp dir, never a hardcoded scratch dir.
    let fake = std::env::temp_dir().join(format!("m10-fake-game.bin-{}", std::process::id()));
    std::fs::write(&fake, [0xC3, 0x00, 0x00]).expect("write the fake game");
    let fake = fake.to_string_lossy().into_owned();
    let (ok, _stdout, stderr) = i8080(&["play", &fake]);
    assert!(!ok, "play without a terminal must exit non-zero");
    assert_eq!(stderr.lines().count(), 1, "exactly one line: {stderr}");
    assert!(stderr.contains("terminal"), "{stderr}");
}
