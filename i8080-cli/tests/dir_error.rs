//! Fix: `i8080 cpm <dir>` on a directory must name the real problem —
//! `i8080: cpm: <path>: is a directory` on stderr, exactly one line, exit 1 —
//! instead of the extension error ("not a .COM program (wrong file extension)")
//! that tells a user who pointed at a folder they misnamed a file. A regular
//! file without a .COM extension keeps the extension error.

use std::path::{Path, PathBuf};
use std::process::Command;

/// A uniquely named directory under the temp dir; removed by the caller.
fn tmp_dir(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("i8080-dir-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&path).expect("create temp dir");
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

/// The item's contract for a directory: rc 1, exactly one stderr line, empty
/// stdout, no panic, and the line names the real problem.
fn assert_directory_error(what: &str, ok: bool, stdout: &[u8], stderr: &[u8]) {
    assert!(!ok, "{what}: a directory must exit 1, not run");
    assert!(
        stdout.is_empty(),
        "{what}: stdout must stay empty on an error"
    );
    let text = String::from_utf8_lossy(stderr);
    assert!(!text.contains("panic"), "{what}: never a panic: {text:?}");
    assert_eq!(
        text.trim().lines().count(),
        1,
        "{what}: exactly one line on stderr, got: {text:?}"
    );
    assert!(
        text.to_lowercase().contains("is a directory"),
        "{what}: the line must name the real problem, got: {text:?}"
    );
    assert!(
        !text.contains("wrong file extension"),
        "{what}: must not blame the file name, got: {text:?}"
    );
    assert!(
        !text.contains("cannot read"),
        "{what}: must not fall through to the read error either, got: {text:?}"
    );
}

#[test]
fn plain_directory_argument_says_is_a_directory() {
    // The item's own shape: `./target/release/i8080 cpm fixtures` — the
    // directory the README names constantly — gets "is a directory", not the
    // extension error.
    let dir = tmp_dir("plain");
    let (ok, stdout, stderr) = run_cpm(&dir);
    std::fs::remove_dir(&dir).ok();
    assert_directory_error("plain directory", ok, &stdout, &stderr);
}

#[test]
fn directory_named_com_still_says_is_a_directory() {
    // The directory check must run before the extension check, so even a
    // directory called `thing.com` names the real problem.
    let dir = tmp_dir("com");
    let dir = dir.join("thing.com");
    std::fs::create_dir(&dir).expect("create temp .com dir");
    let (ok, stdout, stderr) = run_cpm(&dir);
    std::fs::remove_dir(&dir).ok();
    assert_directory_error("directory named .com", ok, &stdout, &stderr);
}

#[test]
fn regular_file_without_com_extension_keeps_extension_error() {
    // Control: a real file (not a directory) without a .COM extension keeps
    // the one-line extension error — the directory fix changes only the
    // directory case.
    let path = std::env::temp_dir().join(format!("i8080-dir-file-{}", std::process::id()));
    std::fs::write(&path, b"plain text not 8080 code\n").expect("write temp file");
    let (ok, stdout, stderr) = run_cpm(&path);
    std::fs::remove_file(&path).ok();
    assert!(!ok, "a non-.COM file must exit 1");
    assert!(stdout.is_empty(), "stdout stays empty on an error");
    let text = String::from_utf8_lossy(&stderr);
    assert!(!text.contains("panic"), "never a panic: {text:?}");
    assert_eq!(text.trim().lines().count(), 1, "one line: {text:?}");
    assert!(
        text.contains("wrong file extension"),
        "the extension error stays for real files: {text:?}"
    );
}
