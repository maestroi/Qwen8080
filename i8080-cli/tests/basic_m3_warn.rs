//! M3 ground truth: the no-image lost-saves warning. GOAL outcome 3 /
//! ACCEPTANCE M3: "Without an image, BASIC runs on a blank in-memory disk,
//! and the one line shown before the sign-on says that saved programs are
//! lost on exit." Ground truth is GOAL's own wording (a line before the
//! sign-on containing "lost"), never this program's output. M3a's guarantee
//! stays: with an image, BASIC starts with no warning line.
//!
//! Red before the fix: the bare run's first line IS the sign-on — there is
//! no line before it (observed 2026-12-15: `BBC BASIC (Z80) Version 5.00`
//! on row 1, no warning).

use std::process::Command;

fn i8080(args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_i8080"))
        .args(args)
        .output()
        .expect("failed to run the i8080 binary");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Index of the first sign-on line, or None.
fn signon_idx(lines: &[&str]) -> Option<usize> {
    lines
        .iter()
        .position(|l| l.contains("BBC BASIC (Z80) Version 5.00"))
}

#[test]
fn bare_basic_warns_lost_saves_before_the_signon() {
    let d = scratch("m3-warn-test");
    let keys = d.join("keys");
    std::fs::write(&keys, "100 BYE\n100 \n").unwrap();
    let (rc, stdout, stderr) = i8080(&["basic", "--headless", "--keys", keys.to_str().unwrap()]);
    assert_eq!(rc, 0, "bare basic exited {rc} (want 0): {stderr}");
    let cr = stdout.replace('\r', "");
    let lines: Vec<&str> = cr.lines().collect();
    let idx = signon_idx(&lines).unwrap_or_else(|| panic!("no sign-on in bare basic output: {cr}"));
    assert!(
        idx > 0,
        "the sign-on is on the first line — no warning line before it \
         (GOAL outcome 3: the one line before the sign-on says saved \
         programs are lost on exit): {cr}"
    );
    let prev = lines[idx - 1];
    assert!(
        prev.to_ascii_lowercase().contains("lost"),
        "the line before the sign-on ({prev:?}) does not say saved \
         programs are lost on exit (GOAL outcome 3)"
    );
    // GOAL says "the one line": exactly one warning line, not two.
    if idx > 1 {
        assert!(
            !lines[idx - 2].to_ascii_lowercase().contains("lost"),
            "more than one warning line before the sign-on (GOAL \
             outcome 3 says the ONE line): {cr}"
        );
    }
}

#[test]
fn basic_with_image_starts_without_a_warning() {
    let d = scratch("m3-warn-test");
    let img = d.join("work.img");
    let s = img.to_str().unwrap();
    let (rc, _, err) = i8080(&["mkdisk", "--force", s]);
    assert_eq!(rc, 0, "mkdisk {s}: {err}");
    let keys = d.join("keys2");
    std::fs::write(&keys, "100 BYE\n100 \n").unwrap();
    let out = Command::new("timeout")
        .args([
            "240",
            env!("CARGO_BIN_EXE_i8080"),
            "basic",
            "--headless",
            "--keys",
            keys.to_str().unwrap(),
            s,
        ])
        .output()
        .expect("failed to run the bounded basic");
    let rc = out.status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    assert_eq!(
        rc, 0,
        "basic with an image exited {rc} (want 0, M3a): {stdout}"
    );
    let cr = stdout.replace('\r', "");
    let lines: Vec<&str> = cr.lines().collect();
    let idx = signon_idx(&lines).unwrap_or_else(|| panic!("no sign-on with an image (M3a): {cr}"));
    assert_eq!(
        idx, 0,
        "an image start must show no warning line before the sign-on \
         (M3a/sw03): {cr}"
    );
}
