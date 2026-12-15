//! M4c: `i8080 boot --cpu z80 work.img` boots CP/M on the 4 MB hard-disk
//! image — the emulator loads CP/M itself (the disk has no system tracks),
//! on cold and warm boot. Ground truth is GOAL.md outcome 4 / PLAN M4c: the
//! same one-line sign-on `64K CP/M` and `A>` as the 8" boot; `DIR` at `A>`
//! lists the Digital Research tools; `STAT` reports about 4 MB of space
//! (`A: R/W, Space: 4080k` — the check's `Space: 4[01][0-9][0-9]k` range);
//! a second image of either kind works as drive B: (`DIR B:` lists it).
//!
//! Run against the real binary: on the old code `boot` rejects the 4 MB
//! image ("not a 256256-byte CP/M image", exit 1) — red for a real reason.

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

fn tmp_dir(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("i8080-m4c-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&path).expect("create temp dir");
    path
}

/// The GOAL outcome-4 verdicts on a headless cold boot: sign-on, `A>`,
/// `DIR` listing the tools, `STAT` about 4 MB, `DIR B:` listing the second
/// image (a file put on it, so B: is provably the second image, not A:).
#[test]
fn hd_boot_dir_stat_and_drive_b() {
    let d = tmp_dir("boot");
    let hd = d.join("hd.img");
    let cpm = d.join("cpm.img");
    let (rc, _o, err) = i8080(&["mkdisk", "--hd", hd.to_str().unwrap()]);
    assert_eq!(rc, 0, "mkdisk --hd failed: {err}");
    let (rc, _o, err) = i8080(&["mkdisk", "--force", cpm.to_str().unwrap()]);
    assert_eq!(rc, 0, "mkdisk failed: {err}");
    // A file only `DIR B:` can print: B: is the second image, not A:.
    let note = d.join("NOTE.TXT");
    std::fs::write(&note, "B: drive probe\n").unwrap();
    let (rc, _o, err) = i8080(&["disk", "put", cpm.to_str().unwrap(), note.to_str().unwrap()]);
    assert_eq!(rc, 0, "disk put failed: {err}");

    let keys = d.join("keys");
    std::fs::write(
        &keys,
        "100 DIR\n100 \n100 STAT\n100 \n100 DIR B:\n100 \n100 ^]\n",
    )
    .unwrap();
    let (rc, out, err) = i8080(&[
        "boot",
        "--cpu",
        "z80",
        "--headless",
        "--keys",
        keys.to_str().unwrap(),
        hd.to_str().unwrap(),
        cpm.to_str().unwrap(),
    ]);
    assert_eq!(
        rc, 0,
        "boot on the hd image exited {rc}; stderr: {err}\nstdout: {out}"
    );
    assert!(
        out.contains("64K CP/M"),
        "no one-line sign-on on the hd boot; stdout: {out}"
    );
    assert!(out.contains("A>"), "no A> prompt; stdout: {out}");
    assert!(
        out.contains("PIP"),
        "DIR at A> does not list the Digital Research tools; stdout: {out}"
    );
    // STAT: a `Space: NNNNk` line in GOAL's about-4 MB range (4[01][0-9][0-9]k).
    let stat = out
        .lines()
        .find(|l| l.contains("Space: "))
        .unwrap_or_else(|| panic!("STAT printed no 'Space: ' line; stdout: {out}"));
    let rest = stat.split("Space: ").nth(1).unwrap();
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    assert!(
        digits.len() >= 4 && digits.starts_with('4') && matches!(digits.as_bytes()[1], b'0' | b'1'),
        "STAT space {stat:?} is not about 4 MB (GOAL: 4[01][0-9][0-9]k); stdout: {out}"
    );
    assert!(
        rest.contains('k') || rest.contains('K'),
        "STAT space {stat:?} has no 'k' unit"
    );
    // DIR prints `NOTE     TXT` — name and type space-padded, no dot.
    assert!(
        out.lines().any(|l| l.contains("NOTE") && l.contains("TXT")),
        "DIR B: does not list the second image's file; stdout: {out}"
    );
}

/// GOAL: "the emulator loads CP/M itself on cold and warm boot" — a Ctrl-C
/// warm boot (the vector at 0) restores the system from the emulator's own
/// copy (the disk has no system tracks) and reaches a second `A>` that still
/// serves `DIR`.
#[test]
fn hd_boot_warm_boot_reloads_the_system() {
    let d = tmp_dir("warm");
    let hd = d.join("hd.img");
    let (rc, _o, err) = i8080(&["mkdisk", "--hd", hd.to_str().unwrap()]);
    assert_eq!(rc, 0, "mkdisk --hd failed: {err}");
    let keys = d.join("keys");
    std::fs::write(&keys, "100 DIR\n100 \n100 ^C\n100 DIR\n100 \n100 ^]\n").unwrap();
    let (rc, out, err) = i8080(&[
        "boot",
        "--cpu",
        "z80",
        "--headless",
        "--keys",
        keys.to_str().unwrap(),
        hd.to_str().unwrap(),
    ]);
    assert_eq!(rc, 0, "boot exited {rc}; stderr: {err}\nstdout: {out}");
    let prompts = out.matches("A>").count();
    assert!(
        prompts >= 2,
        "warm boot reached no second A> (prompts: {prompts}); stdout: {out}"
    );
    // Both DIR runs list the tools: the warm-booted system works.
    let dirs = out.lines().filter(|l| l.contains("PIP")).count();
    assert!(
        dirs >= 2,
        "the warm-booted system does not list the tools (DIR lines: {dirs}); stdout: {out}"
    );
}
