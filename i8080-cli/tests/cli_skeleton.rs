//! M1 skeleton tests: the `i8080` binary exists. Real subcommands (cpm, asm,
//! play, TUI) land in later milestones; until then it prints usage and fails.

use std::process::Command;

#[test]
fn no_arguments_prints_usage_and_exits_nonzero() {
    let out = Command::new(env!("CARGO_BIN_EXE_i8080"))
        .output()
        .expect("failed to run the i8080 binary");
    assert!(
        !out.status.success(),
        "bare i8080 must not succeed until commands exist"
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("usage"), "stderr was: {stderr}");
    assert!(stderr.contains("cpm"), "stderr was: {stderr}");
}
