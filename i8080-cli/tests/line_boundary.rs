//! Fix: the runner ends a CP/M program's console output on a line boundary,
//! so the shell prompt never concatenates with the last line. TST8080 prints
//! `CPU IS OPERATIONAL` with no trailing newline of its own; a run that
//! printed must end with exactly one newline — not zero (prompt glues to the
//! last line) and not two (a spurious blank line). A program that printed
//! nothing keeps an empty stdout: no newline is invented for it.

use std::path::Path;
use std::process::Command;

/// A program that BDOS-prints `msg` (fn 2, one byte at a time) then exits
/// (fn 0) — the m3_cpm/silent_run_note family, generalized to any message.
fn print_program(msg: &[u8]) -> Vec<u8> {
    let mut code = vec![0x31, 0x00, 0xFF]; // LXI SP,0FF00h
    for &byte in msg {
        code.extend_from_slice(&[0x1E, byte]); // MVI E,byte
        code.extend_from_slice(&[0x0E, 0x02]); // MVI C,2 -> BDOS fn 2
        code.extend_from_slice(&[0xCD, 0x05, 0x00]); // CALL 5
    }
    code.extend_from_slice(&[0x0E, 0x00]); // MVI C,0 -> exit
    code.extend_from_slice(&[0xCD, 0x05, 0x00]); // CALL 5
    code
}

/// Write `code` to a uniquely-named .COM in the temp dir; return the path.
fn tmp_file(tag: &str, bytes: &[u8]) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("i8080-line-{tag}-{}.com", std::process::id()));
    std::fs::write(&path, bytes).expect("write temp .COM");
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

#[test]
fn tst8080_output_ends_on_a_line_boundary() {
    // Ground truth: the reference TST8080.COM's console output ends with
    // ` CPU IS OPERATIONAL` and no newline; the runner must end the run on
    // a line boundary — the item's own check is `| tail -c 1 | wc -l |
    // grep -qx 1`, i.e. the last byte of stdout must be a newline.
    let tst = Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/TST8080.COM");
    if !tst.exists() {
        eprintln!("skip: fixtures/TST8080.COM not fetched");
        return;
    }
    let (ok, stdout, _stderr) = run_cpm(&tst);
    assert!(ok, "TST8080.COM must exit 0");
    assert!(
        stdout.ends_with(b"\n"),
        "the run must end on a line boundary; last bytes: {:?}",
        &stdout[stdout.len().saturating_sub(10)..]
    );
    assert!(
        String::from_utf8_lossy(&stdout).contains("CPU IS OPERATIONAL"),
        "GOAL.md's verdict must be on stdout"
    );
}

#[test]
fn program_without_trailing_newline_gets_exactly_one_appended() {
    // Prints "HI" with no newline: the runner appends exactly one \n — not
    // zero (the shell prompt concatenates) and not two (a blank line).
    let path = tmp_file("hi", &print_program(b"HI"));
    let (ok, stdout, _stderr) = run_cpm(&path);
    std::fs::remove_file(&path).ok();
    assert!(ok, "exit 0 expected");
    assert_eq!(stdout, b"HI\n", "one line boundary, no doubling");
}

#[test]
fn program_ending_in_newline_is_left_alone() {
    // Prints "HI\n": the last console byte is already a newline, so nothing
    // is appended — no spurious blank line.
    let path = tmp_file("hlnl", &print_program(b"HI\n"));
    let (ok, stdout, _stderr) = run_cpm(&path);
    std::fs::remove_file(&path).ok();
    assert!(ok, "exit 0 expected");
    assert_eq!(stdout, b"HI\n", "an existing newline is not doubled");
}

#[test]
fn silent_program_stdout_stays_empty() {
    // The line-boundary newline must not be invented for a program that
    // printed nothing: stdout stays empty (the one-line note stays on
    // stderr, exactly as the silent-run contract requires).
    let path = tmp_file("hlt", &[0x76]); // HLT
    let (ok, stdout, stderr) = run_cpm(&path);
    std::fs::remove_file(&path).ok();
    assert!(ok, "a completed silent run still exits 0");
    assert!(stdout.is_empty(), "no newline for a silent run");
    let text = String::from_utf8_lossy(&stderr);
    assert!(
        text.contains("no console output"),
        "the one-line note stays: {text:?}"
    );
}
