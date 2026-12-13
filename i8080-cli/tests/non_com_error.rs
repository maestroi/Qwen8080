//! Fix: a `cpm` argument that is not a .COM program — a wrong extension, no
//! extension, or garbage like README.md — prints a one-line error on stderr
//! and exits 1 (GOAL.md: "a missing or invalid file gives a one-line error
//! and exit code 1"), instead of running it and reporting "ran but produced
//! no console output" with rc 0. A valid .COM that prints nothing keeps the
//! one-line note and rc 0.

use std::path::{Path, PathBuf};
use std::process::Command;

/// A program that BDOS-prints "HI" (fn 2 twice) then exits (fn 0) — valid
/// 8080 code, used as binary content behind a wrong extension.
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

/// Write `bytes` to `<tag>-<pid><ext>` in the temp dir; return the path.
fn tmp_file(tag: &str, ext: &str, bytes: &[u8]) -> PathBuf {
    let path = std::env::temp_dir().join(format!("i8080-noncom-{tag}-{}{ext}", std::process::id()));
    std::fs::write(&path, bytes).expect("write temp file");
    path
}

fn run_cpm(path: &Path) -> (bool, Vec<u8>, Vec<u8>) {
    let out = Command::new(env!("CARGO_BIN_EXE_i8080"))
        .arg("cpm")
        .arg(path)
        .output()
        .expect("run i8080 cpm");
    (out.status.success(), out.stdout, out.stderr)
}

/// Assert the item's error contract: rc 1, exactly one stderr line, empty
/// stdout, no panic.
fn assert_one_line_error(path: &Path, ok: bool, stdout: &[u8], stderr: &[u8]) {
    assert!(!ok, "{} must exit 1, not run", path.display());
    assert!(stdout.is_empty(), "stdout must stay empty on an error");
    let text = String::from_utf8_lossy(stderr);
    assert!(!text.contains("panic"), "never a panic: {text:?}");
    assert_eq!(
        text.trim().lines().count(),
        1,
        "exactly one line on stderr, got: {text:?}"
    );
    assert!(
        text.contains("i8080: cpm:"),
        "the line must be the runner's error, got: {text:?}"
    );
}

#[test]
fn garbage_text_file_with_wrong_extension_errors() {
    // The item's "garbage" case: plain text behind a .txt name must not run.
    let path = tmp_file("txt", ".txt", b"plain text not 8080 code\n");
    let (ok, stdout, stderr) = run_cpm(&path);
    std::fs::remove_file(&path).ok();
    assert_one_line_error(&path, ok, &stdout, &stderr);
}

#[test]
fn readme_like_file_errors_with_one_line() {
    // The item's own check shape: `./target/release/i8080 cpm README.md`
    // must give a one-line error on stderr and exit 1 (GOAL.md's invalid-file
    // contract), not the old "ran but produced no console output" rc 0.
    let readme = Path::new(env!("CARGO_MANIFEST_DIR")).join("../README.md");
    let (ok, stdout, stderr) = run_cpm(&readme);
    assert_one_line_error(&readme, ok, &stdout, &stderr);
}

#[test]
fn file_without_extension_errors() {
    // Valid 8080 bytes but no extension: still not a .COM program.
    let path = tmp_file("noext", "", PRINT_HI);
    let (ok, stdout, stderr) = run_cpm(&path);
    std::fs::remove_file(&path).ok();
    assert_one_line_error(&path, ok, &stdout, &stderr);
}

#[test]
fn binary_with_wrong_extension_errors_without_running() {
    // A real program behind a .bin name must not run and print: the wrong
    // extension is the error, stdout stays empty.
    let path = tmp_file("bin", ".bin", PRINT_HI);
    let (ok, stdout, stderr) = run_cpm(&path);
    std::fs::remove_file(&path).ok();
    assert_one_line_error(&path, ok, &stdout, &stderr);
}

#[test]
fn valid_lowercase_com_that_prints_nothing_keeps_note_and_rc0() {
    // The item's control: `printf '\303\000\000' > silent.com` (JMP 0000h →
    // halt, prints nothing) keeps the one-line "ran but produced no console
    // output" note on stderr and exits 0.
    let path = tmp_file("silent", ".com", &[0xC3, 0x00, 0x00]);
    let (ok, stdout, stderr) = run_cpm(&path);
    std::fs::remove_file(&path).ok();
    assert!(ok, "a valid .COM that ran must exit 0");
    assert!(stdout.is_empty(), "stdout stays pure program output");
    let text = String::from_utf8_lossy(&stderr);
    assert_eq!(text.trim().lines().count(), 1, "one line: {text:?}");
    assert!(
        text.contains("no console output"),
        "the one-line note: {text:?}"
    );
}

#[test]
fn valid_uppercase_com_still_runs_and_prints() {
    // Case-insensitive extension: a printing .COM keeps working, no note.
    let path = tmp_file("hi", ".COM", PRINT_HI);
    let (ok, stdout, stderr) = run_cpm(&path);
    std::fs::remove_file(&path).ok();
    assert!(ok, "exit 0 expected");
    // The line-boundary fix appends the newline the program did not print.
    assert_eq!(stdout, b"HI\n", "BDOS output, ended on a line boundary");
    assert!(
        !String::from_utf8_lossy(&stderr).contains("no console output"),
        "a program that printed gets no note"
    );
}

#[test]
fn real_fixture_com_still_prints_its_verdict() {
    // Ground-truth control: the reference TST8080.COM (fetched by the
    // checks/ scripts) must still run and print GOAL.md's verdict.
    let tst = Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/TST8080.COM");
    if !tst.exists() {
        eprintln!("skip: fixtures/TST8080.COM not fetched");
        return;
    }
    let (ok, stdout, stderr) = run_cpm(&tst);
    assert!(ok, "TST8080.COM must exit 0");
    assert!(
        String::from_utf8_lossy(&stdout).contains("CPU IS OPERATIONAL"),
        "GOAL.md verdict on stdout"
    );
    assert!(
        String::from_utf8_lossy(&stderr).trim().is_empty(),
        "a printing program gets no runner note: {stderr:?}"
    );
}
