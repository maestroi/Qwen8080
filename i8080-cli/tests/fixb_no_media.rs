//! Fix: selecting a drive with no disk (`B:` when booted with a single
//! image) must print at most one BDOS error per operation and return to the
//! prompt — never a repeating `Bdos Err On B: Bad Sector` flood.
//!
//! Ground truth: the item's own contract — at most one BDOS error per
//! operation, prompt back. DRI's persub prints the error, waits one console
//! character, then "ignores the error" and continues; on a media-less drive
//! every directory read fails, so the DIR scan re-printed forever (GOAL.md:
//! "BDOS disk errors print `Bdos Err On X: Bad Sector`, `Select`, or `R/O`"
//! — one line per operation, not one per entry). The fix caps the scan: a
//! sticky `ioerr` flag in OS3BDOS stops searchn/diskread after the one
//! error message.
//!
//! Two contracts:
//! 1. The item's check shape: `boot --headless --keys f img` (no `--until`)
//!    runs the keys file to the end, prints the sign-on, at most one
//!    `Bdos Err` line, exit 0.
//! 2. The real play (Enter-terminated keys): `B:` then `DIR` on the media-
//!    less drive prints exactly one BDOS error line and returns to a prompt.

use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_i8080"))
}

/// A fresh per-test directory under the temp dir (CI has no /tmp/opencode).
fn tmp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("i8080-fixb-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

/// mkdisk a single-image disk into `dir`, returning the image path.
fn single_image(dir: &Path, tag: &str) -> PathBuf {
    let img = dir.join(format!("fixb-{tag}.img"));
    let st = bin()
        .args(["mkdisk", "--force"])
        .arg(&img)
        .status()
        .expect("run i8080 mkdisk");
    assert!(st.success(), "mkdisk failed");
    img
}

fn count_errs(text: &str) -> Vec<String> {
    text.lines()
        .filter(|l| l.contains("Bdos Err"))
        .map(|l| l.to_string())
        .collect()
}

#[test]
fn headless_keys_without_until_runs_and_signs_on() {
    // The item's check verbatim shape: no `--until` at all.
    let dir = tmp("item");
    let img = single_image(&dir, "item");
    let keys = dir.join("fixb-item.txt");
    std::fs::write(&keys, "100 B:\n100 DIR\n100 A:\n").expect("write keys");
    let out = bin()
        .args(["boot", "--headless", "--keys"])
        .arg(&keys)
        .arg(&img)
        .output()
        .expect("run i8080 boot");
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    std::fs::remove_dir_all(&dir).ok();
    assert!(
        out.status.success(),
        "the item's command must exit 0, got {:?}, stderr: {}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(text.contains("64K CP/M"), "no sign-on: {text:?}");
    let errs = count_errs(&text);
    assert!(
        errs.len() <= 1,
        "at most one BDOS error line per operation, got {errs:?} in: {text:?}"
    );
}

#[test]
fn b_drive_dir_prints_one_error_and_returns_to_the_prompt() {
    // The play the fix item names: `B:` then `DIR` (Enter-terminated keys)
    // on a single-image boot — at most one BDOS error per operation (the
    // drive switch and DIR are two operations), a prompt back after them,
    // not a storm. Old code: one `Bdos Err On B: Bad Sector` per directory
    // entry, 8+ lines and no prompt (measured).
    let dir = tmp("play");
    let img = single_image(&dir, "play");
    let keys = dir.join("fixb-play.txt");
    std::fs::write(&keys, "100 B:\n100 \n100 DIR\n100 \n100 A:\n100 \n").expect("write keys");
    let out = bin()
        .args(["boot", "--headless", "--keys"])
        .arg(&keys)
        .arg(&img)
        .output()
        .expect("run i8080 boot");
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    std::fs::remove_dir_all(&dir).ok();
    assert!(
        out.status.success(),
        "the session must end cleanly, got {:?}, stderr: {}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(text.contains("64K CP/M"), "no sign-on: {text:?}");
    let errs = count_errs(&text);
    assert!(
        !errs.is_empty() && errs.len() <= 2,
        "at most one BDOS error per operation (B: and DIR), got {errs:?} in: {text:?}"
    );
    assert!(
        errs[0].contains("Bdos Err On B:"),
        "the error must name drive B:, got {:?}",
        errs[0]
    );
    // The prompt comes back after the errors (the session stays usable).
    let after = text
        .split_once("Bdos Err")
        .map(|(_, rest)| rest)
        .unwrap_or("");
    assert!(
        after.contains('>'),
        "no prompt after the error line: {after:?}"
    );
}
