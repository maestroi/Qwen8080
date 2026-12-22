//! T4 ground truth: `*BYE` in `i8080 basic` leaves the emulator back at the
//! host shell — GOAL outcome 2 as the operator restored it in 552d9cb:
//! "`*BYE` ... leaves the emulator back at the shell prompt on a clean line,
//! with the terminal as it was". The exit command is the unmodified COM's —
//! `*BYE`, the OSCLI BYE (BBCZ80 src/DIST.Z80's REBOOT = RST 0 warm boot;
//! bare `BYE` answers "Mistake") — and the warm boot must end the session:
//! in `basic` mode the embedded CP/M is an implementation detail, so the
//! emulator exits before the guest's warm boot can reload it to `A>`.
//!
//! Ground truth, not this program's output: the sign-on strings are BBCZ80
//! src/MAIN.Z80's VERMSG/NOTICE (pinned by basic_m2a); the RUN results are
//! the program's own arithmetic (1, 4, 9); the exit command and its warm
//! boot are the reference's (src/DIST.Z80, GOAL's facts); GOAL outcome 2
//! (restored) names the verdict: back at the shell, on a clean line — so the
//! headless run ends 0 at the exit command and never prints CP/M's `A>`.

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

/// GOAL outcome 2 (restored), headless: the program runs, LIST shows it,
/// and `*BYE` ends the session — exit 0, no CP/M `A>` anywhere (the warm
/// boot never reloads the system; the emulator leaves back at the shell),
/// the run's last word the `*BYE` echo on a clean line.
#[test]
fn basic_bye_leaves_the_emulator_not_cpm() {
    let dir = scratch("opencode-t4-by");
    let k = dir.join("keys");
    std::fs::write(
        &k,
        "100 10 FOR I=1 TO 3\n100 \n100 20 PRINT I*I\n100 \n100 30 NEXT\n100 \n\
         100 RUN\n100 \n100 LIST\n100 \n100 *BYE\n100 \n",
    )
    .unwrap();
    let (rc, out, err) = i8080(&["basic", "--headless", "--keys", k.to_str().unwrap()]);
    assert_eq!(
        rc, 0,
        "basic must exit 0 at *BYE (GOAL outcome 2 restored); stderr: {err}\nstdout: {out}"
    );
    assert!(
        out.contains("BBC BASIC (Z80) Version 5.00"),
        "no sign-on (GOAL outcome 2): {out}"
    );
    assert!(
        out.contains("(C) Copyright R.T.Russell 2025"),
        "no copyright line (GOAL outcome 2): {out}"
    );
    let lines: Vec<String> = out
        .lines()
        .map(|l| l.trim_end_matches('\r').to_string())
        .collect();
    for v in ['1', '4', '9'] {
        assert!(
            lines.iter().any(|l| l.ends_with(v)),
            "RUN output has no line ending in '{v}' (GOAL outcome 2): {out}"
        );
    }
    // The verdict: back at the shell, not at CP/M. The warm boot ends the
    // session, so CP/M's prompt never appears — the old `A>`-after-`*BYE`
    // pin is the outdated side (sw02/basic_m2 realigned in the same increment).
    assert!(
        !out.contains("A>"),
        "*BYE left the guest at CP/M's 'A>' instead of the host shell (T4; GOAL outcome 2 restored): {out}"
    );
    // Clean line: the run ends on the exit command's echo, not mid-output.
    let last = lines
        .iter()
        .rev()
        .find(|l| !l.trim().is_empty())
        .expect("empty output");
    assert!(
        last.ends_with("*BYE"),
        "the run must end on the '*BYE' echo on a clean line (GOAL outcome 2): last line '{last}'"
    );
    assert!(
        !out.contains("Mistake"),
        "the exit command must be accepted, not a Mistake: {out}"
    );
    assert!(
        !out.contains("panic"),
        "a panic is never the answer (GOAL): {out}"
    );
}

/// The same with a disk image (GOAL outcome 3's shape): `*BYE` still leaves
/// the emulator — the warm boot does not reload the image's CP/M to `A>`.
#[test]
fn basic_image_bye_leaves_the_emulator_not_cpm() {
    let dir = scratch("opencode-t4-by-img");
    let img = dir.join("work.img");
    let (rc, _out, err) = i8080(&["mkdisk", "--force", img.to_str().unwrap()]);
    assert_eq!(rc, 0, "mkdisk --force failed: {err}");
    let k = dir.join("keys");
    std::fs::write(&k, "100 *BYE\n100 \n").unwrap();
    let (rc, out, err) = i8080(&[
        "basic",
        "--headless",
        "--keys",
        k.to_str().unwrap(),
        img.to_str().unwrap(),
    ]);
    assert_eq!(
        rc, 0,
        "basic with an image must exit 0 at *BYE (GOAL outcome 2 restored); stderr: {err}\nstdout: {out}"
    );
    assert!(
        !out.contains("A>"),
        "*BYE left the guest at CP/M's 'A>' instead of the host shell (T4): {out}"
    );
    assert!(
        !out.contains("panic"),
        "a panic is never the answer (GOAL): {out}"
    );
}
