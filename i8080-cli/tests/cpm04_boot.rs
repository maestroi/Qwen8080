//! M4 ground truth: `i8080 boot cpm.img` boots the real CP/M 2.2
//! (ACCEPTANCE.md M4, GOAL.md outcomes 3 and 7). Ground truth is GOAL.md /
//! ACCEPTANCE.md — the sign-on `64K CP/M 2.2` plus the emulator version, the
//! `A>` prompt, `DIR` listing the tools in CP/M's own format (`A: PIP ...`),
//! `TYPE` of a missing file printing `NO FILE`, Ctrl-C warm-booting back to a
//! second `A>`, and the headless run reaching the prompt and printing the
//! console output. Run against the real binary (the product surface the
//! gate `checks/cpm04.sh` measures), so the test fails on a product without
//! `boot` (unknown command -> usage block, exit 1) for a real reason.

use std::path::PathBuf;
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

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A fresh mkdisk image (mkdisk exists since M3; the boot half is what is
/// under test).
fn make_image(name: &str) -> PathBuf {
    let dir = scratch("opencode-cpm04-boot");
    let img = dir.join(name);
    let _ = std::fs::remove_file(&img);
    let (rc, _out, err) = i8080(&["mkdisk", img.to_str().unwrap()]);
    assert_eq!(rc, 0, "mkdisk fixture failed: {err}");
    img
}

#[test]
fn headless_boot_reaches_the_prompt_with_signon() {
    let img = make_image("boot-signon.img");
    let (rc, out, err) = i8080(&["boot", "--headless", "--until", "A>", img.to_str().unwrap()]);
    assert_eq!(rc, 0, "headless boot exited {rc}; stderr: {err}");
    assert!(
        out.contains("64K CP/M 2.2"),
        "no '64K CP/M 2.2' sign-on; stdout: {out}"
    );
    assert!(
        out.contains(env!("CARGO_PKG_VERSION")),
        "sign-on does not show the emulator version; stdout: {out}"
    );
    assert!(out.contains("A>"), "no 'A>' prompt; stdout: {out}");
}

#[test]
fn headless_dir_type_and_ctrlc_warm_boot() {
    let dir = scratch("opencode-cpm04-boot");
    let img = dir.join("boot-keys.img");
    let _ = std::fs::remove_file(&img);
    let (rc, _o, err) = i8080(&["mkdisk", img.to_str().unwrap()]);
    assert_eq!(rc, 0, "mkdisk fixture failed: {err}");
    // GOAL outcome 7's keys-file contract: delay-ms + text per line, empty
    // text = Enter, ^C = Ctrl-C (checks/cpm04.sh uses the same file).
    let keys = dir.join("boot-keys.txt");
    std::fs::write(
        &keys,
        "100 DIR\n100 \n100 TYPE ZZZ.NNN\n100 \n100 ^C\n100 \n",
    )
    .unwrap();
    let (rc, out, err) = i8080(&[
        "boot",
        "--headless",
        "--keys",
        keys.to_str().unwrap(),
        "--until",
        "A>",
        img.to_str().unwrap(),
    ]);
    assert_eq!(rc, 0, "headless boot (keys) exited {rc}; stderr: {err}");
    // DIR in CP/M's own format: a line opening with the drive letter and
    // listing PIP (GOAL outcome 3: `A: PIP      COM : ED       COM`).
    assert!(
        out.lines().any(|l| l.contains("A:") && l.contains("PIP")),
        "DIR does not list 'A: ... PIP ...' in CP/M format; stdout: {out}"
    );
    for tool in [
        "PIP", "ED", "ASM", "LOAD", "STAT", "DDT", "DUMP", "SUBMIT", "XSUB",
    ] {
        assert!(
            out.contains(tool),
            "DIR output does not list {tool}; stdout: {out}"
        );
    }
    assert!(
        out.contains("NO FILE"),
        "TYPE of a missing file did not print 'NO FILE'; stdout: {out}"
    );
    assert!(
        out.matches("A>").count() >= 2,
        "Ctrl-C did not warm-boot back to a second 'A>'; stdout: {out}"
    );
}

#[test]
fn boot_missing_image_is_a_one_line_error() {
    let dir = scratch("opencode-cpm04-boot");
    let missing = dir.join("no-such-cpm04.img");
    let _ = std::fs::remove_file(&missing);
    let (rc, _out, err) = i8080(&[
        "boot",
        "--headless",
        "--until",
        "A>",
        missing.to_str().unwrap(),
    ]);
    assert_eq!(rc, 1, "missing image must exit 1, got {rc}");
    assert_eq!(err.lines().count(), 1, "exactly one line: {err}");
    assert!(
        !err.to_ascii_lowercase().contains("panic"),
        "never a panic: {err}"
    );
}

#[test]
fn boot_non_image_is_a_one_line_error() {
    let dir = scratch("opencode-cpm04-boot");
    let bad = dir.join("not-an-image-cpm04.img");
    std::fs::write(&bad, b"this is not a disk image").unwrap();
    let (rc, _out, err) = i8080(&["boot", "--headless", "--until", "A>", bad.to_str().unwrap()]);
    assert_eq!(rc, 1, "non-image must exit 1, got {rc}");
    assert_eq!(err.lines().count(), 1, "exactly one line: {err}");
}
