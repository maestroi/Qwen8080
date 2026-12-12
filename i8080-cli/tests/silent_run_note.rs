//! Fix (revised by the non-.COM fix): a `cpm` run of a *valid* .COM that
//! produces no console output prints a one-line note instead of silent
//! success, and still exits 0 (the program did run); the note goes on stderr
//! so stdout stays pure program output. A non-.COM file (wrong extension,
//! garbage like README.md) is now rejected before it runs — one-line error,
//! exit 1 (see tests/non_com_error.rs); the README.md case below asserts
//! that new contract.

use std::process::Command;

/// Write `code` to a uniquely-named .COM in the temp dir; return the path.
/// (The note contract is for .COM files: the runner rejects any other
/// extension before executing, so the silent-program fixtures must be .COM.)
fn tmp_file(tag: &str, bytes: &[u8]) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("i8080-silent-{tag}-{}.com", std::process::id()));
    std::fs::write(&path, bytes).expect("write temp file");
    path
}

/// A program that BDOS-prints "HI" (fn 2 twice) then exits (fn 0) — the
/// m3_cpm test's program, reused as the "has output" control.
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

fn run_cpm(path: &std::path::Path) -> (bool, Vec<u8>, Vec<u8>) {
    let out = Command::new(env!("CARGO_BIN_EXE_i8080"))
        .arg("cpm")
        .arg(path)
        .output()
        .expect("run i8080 cpm");
    (out.status.success(), out.stdout, out.stderr)
}

#[test]
fn silent_program_prints_a_note_instead_of_total_silence() {
    // A .COM whose only instruction is HLT: it runs to completion and prints
    // nothing. The runner must not exit silently — one line telling the user
    // it ran but produced no console output.
    let path = tmp_file("hlt", &[0x76]);
    let (ok, stdout, stderr) = run_cpm(&path);
    std::fs::remove_file(&path).ok();
    assert!(ok, "a completed run must still exit 0 (the program ran)");
    assert!(stdout.is_empty(), "stdout must stay pure program output");
    let text = String::from_utf8_lossy(&stderr);
    assert!(
        !text.trim().is_empty(),
        "a no-output run must print a one-line note, not stay silent"
    );
    assert!(
        text.contains("no console output"),
        "the note must say the program printed nothing: {text:?}"
    );
    assert_eq!(
        text.trim().lines().count(),
        1,
        "the note must be one line: {text:?}"
    );
}

#[test]
fn wrong_file_like_readme_is_a_one_line_error_not_a_run() {
    // Revised by the non-.COM fix: README.md is not a .COM program, so it
    // must give GOAL.md's invalid-file treatment — one line on stderr, exit
    // 1 — instead of being executed and noted with rc 0. (The old contract,
    // "prints a note, exits 0", was superseded: rc 0 reads as success.)
    let readme = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../README.md");
    let (ok, stdout, stderr) = run_cpm(&readme);
    assert!(
        !ok,
        "a non-.COM file must exit 1 (GOAL.md's invalid-file contract)"
    );
    assert!(stdout.is_empty(), "nothing must run: stdout stays empty");
    let text = String::from_utf8_lossy(&stderr);
    assert_eq!(
        text.trim().lines().count(),
        1,
        "exactly one line on stderr: {text:?}"
    );
}

#[test]
fn program_with_output_prints_it_and_gets_no_note() {
    // The note fires only on a truly silent run; a program that prints keeps
    // its output on stdout and no runner note.
    let path = tmp_file("hi", PRINT_HI);
    let (ok, stdout, stderr) = run_cpm(&path);
    std::fs::remove_file(&path).ok();
    assert!(ok, "exit 0 expected");
    // The line-boundary fix appends the newline the program did not print.
    assert_eq!(stdout, b"HI\n", "BDOS output, ended on a line boundary");
    assert!(
        !String::from_utf8_lossy(&stderr).contains("no console output"),
        "a program that printed must not get the silent-run note"
    );
}
