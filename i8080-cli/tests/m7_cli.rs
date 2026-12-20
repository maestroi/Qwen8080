//! M7 CLI wiring: `i8080 asm <file.asm> -o <out.bin>` must produce the
//! same bytes as the reference TST8080.COM (zero-padded to whole
//! 128-byte records, per GOAL.md). Skipped when the fixtures have not
//! been fetched, so a fresh clone's `./verify.sh` stays green.

use std::path::PathBuf;
use std::process::Command;

fn fixture(name: &str) -> Option<PathBuf> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("fixtures")
        .join(name);
    path.is_file().then_some(path)
}

#[test]
fn asm_tst8080_matches_com() {
    let (Some(asm), Some(com)) = (fixture("TST8080.ASM"), fixture("TST8080.COM")) else {
        eprintln!("fixtures not fetched — skipping");
        return;
    };
    let out = std::env::temp_dir().join(format!("opencode-m7-cli-out.bin-{}", std::process::id()));
    let _ = std::fs::remove_file(&out);
    let status = Command::new(env!("CARGO_BIN_EXE_i8080"))
        .args(["asm", asm.to_str().unwrap(), "-o", out.to_str().unwrap()])
        .output()
        .expect("failed to run the i8080 binary");
    assert!(
        status.status.success(),
        "asm must exit 0 on valid source; stderr: {}",
        String::from_utf8_lossy(&status.stderr)
    );
    let bytes = std::fs::read(&out).expect("out.bin must exist");
    let _ = std::fs::remove_file(&out);

    // GOAL.md: program is 0100h-06C5h = 1478 bytes; the .COM is
    // zero-padded to whole 128-byte records.
    assert_eq!(bytes.len(), 1478, "assembled program must be 1478 bytes");
    let pad = (128 - (bytes.len() % 128)) % 128;
    let mut padded = bytes.clone();
    padded.extend(std::iter::repeat_n(0, pad));
    let com = std::fs::read(&com).expect("read TST8080.COM");
    assert_eq!(
        padded, com,
        "zero-padded asm output must equal TST8080.COM byte for byte"
    );
}

#[test]
fn asm_missing_file_is_one_line_error() {
    // M7 does not refine error wording (M8 does), but a missing source
    // must be a one-line stderr error and exit 1 — never a panic, never
    // a silent success.
    let out = std::env::temp_dir().join(format!(
        "opencode-m7-cli-missing.bin-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&out);
    let status = Command::new(env!("CARGO_BIN_EXE_i8080"))
        .args([
            "asm",
            "/tmp/opencode/definitely-not-here.asm",
            "-o",
            out.to_str().unwrap(),
        ])
        .output()
        .expect("failed to run the i8080 binary");
    assert!(
        !status.status.success(),
        "missing source must exit non-zero"
    );
    let stderr = String::from_utf8_lossy(&status.stderr);
    assert!(!stderr.contains("panic"), "must not panic: {stderr}");
    assert!(
        !stderr.contains("not implemented"),
        "M7 made asm real, so a missing source must give a file error, not the old stub line: {stderr}"
    );
    assert_eq!(
        stderr.lines().count(),
        1,
        "must be exactly one line on stderr: {stderr}"
    );
    assert!(!out.exists(), "no output file on error");
}
