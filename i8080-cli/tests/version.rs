//! Fix: `i8080 --version` prints the version and exits 0, not the usage
//! block with exit 1. A first-time user checking which release binary they
//! installed must get a version number (Cargo.toml workspace version 0.1.0)
//! and success, not a failure.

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

/// The version number documented in Cargo.toml (workspace version 0.5.0,
/// moved by the Spectrum goal's release next-minor move, superseding the
/// 0.4.0 pin); the binary must print exactly this.
const EXPECTED_VERSION: &str = "0.5.0";

#[test]
fn version_exits_zero_and_prints_the_version() {
    let (ok, stdout, _stderr) = i8080(&["--version"]);
    assert!(ok, "--version must exit 0, got failure");
    assert!(
        stdout.contains(EXPECTED_VERSION),
        "--version stdout must contain the Cargo.toml version {EXPECTED_VERSION}, got: {stdout}"
    );
}

#[test]
fn version_is_not_the_usage_block() {
    let (ok, stdout, _stderr) = i8080(&["--version"]);
    assert!(ok, "--version must exit 0, got failure");
    assert!(
        !stdout.contains("usage: i8080"),
        "--version must print the version, not the usage block, got: {stdout}"
    );
}

#[test]
fn help_still_prints_the_usage_block() {
    // Control: --help is unchanged by this fix.
    let (ok, stdout, _stderr) = i8080(&["--help"]);
    assert!(ok, "--help must exit 0");
    assert!(
        stdout.contains("usage: i8080"),
        "--help must keep printing the usage block, got: {stdout}"
    );
}
