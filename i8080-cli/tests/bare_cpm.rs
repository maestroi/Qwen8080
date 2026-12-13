//! Fix: bare `cpm` with no file argument prints exactly one line on stderr
//! and exits 1 — not the whole 4-line usage block. Usage stays available via
//! `--help` and bare `i8080`.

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
fn bare_cpm_exits_one() {
    let (ok, _stdout, _stderr) = i8080(&["cpm"]);
    assert!(!ok, "bare `cpm` (no file) must exit non-zero");
}

#[test]
fn bare_cpm_prints_exactly_one_stderr_line() {
    let (_ok, _stdout, stderr) = i8080(&["cpm"]);
    let lines: Vec<&str> = stderr.lines().filter(|l| !l.is_empty()).collect();
    assert_eq!(
        lines.len(),
        1,
        "bare `cpm` must print exactly one line on stderr, got {lines:?}"
    );
}

#[test]
fn bare_cpm_stderr_is_not_the_usage_block() {
    let (_ok, _stdout, stderr) = i8080(&["cpm"]);
    assert!(
        !stderr.contains("usage:"),
        "bare `cpm` must not print the usage block: {stderr}"
    );
    assert!(
        stderr.contains("cpm"),
        "the one line should mention the cpm command: {stderr}"
    );
}

#[test]
fn bare_cpm_stdout_is_empty() {
    let (_ok, stdout, _stderr) = i8080(&["cpm"]);
    assert!(stdout.is_empty(), "stdout must stay pure: {stdout}");
}

#[test]
fn usage_stays_available_via_help() {
    let (ok, stdout, _stderr) = i8080(&["--help"]);
    assert!(ok, "--help must still exit 0");
    assert!(
        stdout.contains("usage:") && stdout.contains("cpm"),
        "--help must still print the full usage block: {stdout}"
    );
}
