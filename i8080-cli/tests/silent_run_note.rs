//! Fix: a `cpm` run that produces no console output (e.g. a wrong file like
//! README.md) prints a one-line note instead of silent success, so a user who
//! passes the wrong file learns it ran but printed nothing. The run still
//! exits 0 (the program did run); the note goes on stderr so stdout stays
//! pure program output.

use std::process::Command;

/// Write `code` to a uniquely-named file in the temp dir; return the path.
fn tmp_file(tag: &str, bytes: &[u8]) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("i8080-silent-{tag}-{}.bin", std::process::id()));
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
fn wrong_file_like_readme_is_not_silent_success() {
    // The item's own check shape: `i8080 cpm README.md 2>&1 | grep -q .` —
    // running a non-.COM text file must print something (here: the note)
    // instead of exiting 0 in total silence.
    let readme = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../README.md");
    let (ok, stdout, stderr) = run_cpm(&readme);
    assert!(ok, "the file runs as a program image; exit 0 is expected");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&stdout),
        String::from_utf8_lossy(&stderr)
    );
    assert!(
        !combined.trim().is_empty(),
        "cpm README.md must not be a silent success (item check: grep -q .)"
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
    assert_eq!(stdout, b"HI", "BDOS output, in order");
    assert!(
        !String::from_utf8_lossy(&stderr).contains("no console output"),
        "a program that printed must not get the silent-run note"
    );
}
