//! Fix: usage and --help tell the truth about what works.
//! `--help` exits 0, names `cpm` as "run a CP/M program", and never claims
//! commands "land in later milestones" (cpm is done, it is the product);
//! `asm` is implemented (M7) so it must no longer claim "not implemented" —
//! a missing source gives a one-line error — and `play` is implemented (M10):
//! a missing game names the file in one line, never the old stub wording.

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
fn help_exits_zero_and_names_the_cpm_command() {
    let (ok, stdout, _stderr) = i8080(&["--help"]);
    assert!(ok, "--help must exit 0");
    assert!(
        stdout.contains("run a CP/M program"),
        "--help stdout was: {stdout}"
    );
}

#[test]
fn help_never_says_commands_land_in_later_milestones() {
    let (ok, stdout, stderr) = i8080(&["--help"]);
    assert!(ok, "--help must exit 0");
    let all = format!("{stdout}{stderr}");
    assert!(
        !all.contains("later milestones"),
        "--help must not claim work lands in later milestones (cpm is done): {all}"
    );
}

#[test]
fn asm_is_implemented_and_errors_on_missing_file() {
    // M7 made `asm` real: it no longer says "not implemented". Pointing it
    // at a missing source must be a one-line stderr error and exit 1 — the
    // honest contract, not the old stub line and not the generic usage.
    let (ok, _stdout, stderr) = i8080(&[
        "asm",
        "/tmp/opencode/definitely-not-here-m7.asm",
        "-o",
        "/tmp/opencode/definitely-not-here-m7.bin",
    ]);
    assert!(!ok, "asm with a missing source must exit non-zero");
    assert!(
        !stderr.contains("not implemented"),
        "asm is implemented in M7, so it must not claim otherwise: {stderr}"
    );
    assert_eq!(
        stderr.lines().count(),
        1,
        "exactly one line on stderr: {stderr}"
    );
}

#[test]
fn play_is_implemented_and_names_a_missing_game() {
    let (ok, _stdout, stderr) = i8080(&["play", "games/no-such-game-m10.bin"]);
    assert!(!ok, "play with a missing game must not succeed");
    assert!(
        !stderr.contains("not implemented"),
        "play is implemented in M10: {stderr}"
    );
    assert!(
        stderr.contains("no-such-game-m10.bin"),
        "the error must name the file: {stderr}"
    );
    assert_eq!(stderr.lines().count(), 1, "exactly one line: {stderr}");
}

#[test]
fn no_arguments_usage_has_no_milestone_claim() {
    let (ok, stdout, stderr) = i8080(&[]);
    assert!(!ok, "bare i8080 must still exit non-zero");
    let all = format!("{stdout}{stderr}");
    assert!(all.contains("usage"), "usage block missing: {all}");
    assert!(
        all.contains("run a CP/M program"),
        "usage must keep the cpm line: {all}"
    );
    assert!(
        !all.contains("later milestones"),
        "usage must not claim work lands in later milestones: {all}"
    );
}
