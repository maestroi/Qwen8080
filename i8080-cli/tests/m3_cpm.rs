//! M3 integration tests for the `i8080 cpm` subcommand (ACCEPTANCE.md M3):
//! `i8080 cpm <file.com>` runs the program and prints what BDOS printed,
//! exit 0; a missing file gives a one-line error and exit 1, never a panic.
//!
//! The test .COM is hand-assembled M2-family code (LXI SP / MVI E / MVI C /
//! CALL 5), so it compiles and runs against the pre-M3 CLI too — where it
//! fails because the binary is still the usage stub (exit 1, no program
//! output, and the missing-file case prints five usage lines, not one).

use std::process::Command;

/// Write `code` to a uniquely-named .COM in the temp dir; return the path.
fn com_file(tag: &str, code: &[u8]) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("i8080-m3-{tag}-{}.com", std::process::id()));
    std::fs::write(&path, code).expect("write test .COM");
    path
}

/// A program that BDOS-prints "HI" (fn 2 twice) then exits (fn 0).
const PRINT_HI: &[u8] = &[
    0x31, 0x00, 0xFF, // LXI SP,0FF00h
    0x1E, b'H', // MVI E,'H'
    0x0E, 0x02, // MVI C,2   -> BDOS fn 2
    0xCD, 0x05, 0x00, // CALL 5
    0x1E, b'I', // MVI E,'I'
    0x0E, 0x02, // MVI C,2
    0xCD, 0x05, 0x00, // CALL 5
    0x0E, 0x00, // MVI C,0   -> exit
    0xCD, 0x05, 0x00, // CALL 5
];

#[test]
fn cpm_runs_program_prints_bdos_output_exit0() {
    let path = com_file("run", PRINT_HI);
    let out = Command::new(env!("CARGO_BIN_EXE_i8080"))
        .arg("cpm")
        .arg(&path)
        .output()
        .expect("run i8080 cpm");
    std::fs::remove_file(&path).ok();
    assert!(
        out.status.success(),
        "exit must be 0, got {:?}; stderr: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    // The line-boundary fix appends the newline this program did not print,
    // so the shell prompt never concatenates with the last line.
    assert_eq!(out.stdout, b"HI\n", "BDOS output, ended on a line boundary");
}

#[test]
fn cpm_missing_file_one_line_error_exit1_no_panic() {
    let missing = std::env::temp_dir().join(format!(
        "i8080-m3-definitely-absent.COM-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&missing);
    let out = Command::new(env!("CARGO_BIN_EXE_i8080"))
        .arg("cpm")
        .arg(&missing)
        .output()
        .expect("run i8080 cpm on missing file");
    assert!(!out.status.success(), "missing file must exit nonzero");
    assert_eq!(
        out.status.code(),
        Some(1),
        "want exit 1, got {:?}",
        out.status.code()
    );
    let mut combined = Vec::new();
    combined.extend_from_slice(&out.stdout);
    combined.extend_from_slice(&out.stderr);
    let text = String::from_utf8_lossy(&combined);
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    assert_eq!(
        lines.len(),
        1,
        "expected exactly one error line, got: {text:?}"
    );
    assert!(
        !text.to_ascii_lowercase().contains("panic"),
        "must not mention panic: {text:?}"
    );
}
