//! Fix: usage and --help tell the truth about what works.
//! `--help` exits 0, names `cpm` as "run a CP/M program", and never claims
//! commands "land in later milestones" (cpm is done, it is the product);
//! invoking `asm` or `play` says plainly they are not implemented yet
//! instead of printing the generic usage.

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
fn asm_says_it_is_not_implemented_yet() {
    let (ok, _stdout, stderr) = i8080(&["asm", "foo.asm", "-o", "foo.bin"]);
    assert!(!ok, "asm must not pretend to succeed");
    assert!(
        stderr.contains("asm") && stderr.contains("not implemented"),
        "asm must say plainly it is not implemented yet, not print generic usage: {stderr}"
    );
}

#[test]
fn play_says_it_is_not_implemented_yet() {
    let (ok, _stdout, stderr) = i8080(&["play", "games/x.bin"]);
    assert!(!ok, "play must not pretend to succeed");
    assert!(
        stderr.contains("play") && stderr.contains("not implemented"),
        "play must say plainly it is not implemented yet, not print generic usage: {stderr}"
    );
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
