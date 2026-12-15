//! M4a: `i8080 mkdisk --hd work.img` writes the new 4,177,920-byte
//! z80pack-hd image and `i8080 disk ls` lists the Digital Research tools on
//! it; the kind is known from the file size and an image of any other size
//! gives a one-line error, exit 1, no panic, on the disk commands.
//!
//! Ground truth: GOAL.md's facts — 128-byte sectors x 128 sectors x 255
//! tracks (= 4,177,920 bytes), 2K blocks, no system tracks (the directory
//! starts at block 0, linear: skew 0), the nine DRI tools (the same list the
//! 8" mkdisk carries, from cpm/tools/). The image is read back byte-wise
//! here (directory entry 0 at offset 0, PIP.COM's data at block 16 = byte
//! 32,768), never through this project's own parser.

use std::path::{Path, PathBuf};
use std::process::Command;

const HD_SIZE: u64 = 4_177_920; // 128 * 128 * 255, GOAL.md
const TOOLS: [&str; 9] = [
    "PIP.COM",
    "ED.COM",
    "ASM.COM",
    "LOAD.COM",
    "STAT.COM",
    "DDT.COM",
    "DUMP.COM",
    "SUBMIT.COM",
    "XSUB.COM",
];

fn i8080(args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_i8080"))
        .args(args)
        .output()
        .expect("failed to run the i8080 binary");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn tmp_dir(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("i8080-m4a-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&path).expect("create temp dir");
    path
}

/// `mkdisk --hd` writes exactly HD_SIZE bytes; `disk ls` on it lists the
/// nine tools; the raw bytes confirm the layout (no system tracks: entry 0
/// at offset 0 is PIP; PIP.COM's data at block 16 = byte 32768 matches the
/// committed reference tool file).
#[test]
fn hd_image_size_and_tools() {
    let d = tmp_dir("hd");
    let hd = d.join("hd.img");
    let hd_s = hd.to_str().unwrap().to_string();
    let (ok, _out, err) = i8080(&["mkdisk", "--hd", &hd_s]);
    assert!(
        ok,
        "mkdisk --hd must exit 0 (the flag must exist), stderr: {err}"
    );
    assert_eq!(
        std::fs::metadata(&hd).expect("image written").len(),
        HD_SIZE,
        "the image must be 128x128x255 bytes (GOAL.md)"
    );

    let (ok, out, err) = i8080(&["disk", "ls", &hd_s]);
    assert!(ok, "disk ls on the hd image must exit 0: {err}");
    for tool in TOOLS {
        assert!(
            out.lines().any(|l| l == tool),
            "disk ls must list {tool}, got: {out:?}"
        );
    }

    // Independent byte-level readback of the layout.
    let img = std::fs::read(&hd).expect("read image");
    // No system tracks: the directory starts at block 0 — entry 0 is PIP.
    assert_eq!(&img[0], &0, "entry 0's disk/user byte must be 00h");
    assert_eq!(&img[1..9], b"PIP     ", "entry 0 must be PIP at offset 0");
    assert_eq!(&img[9..12], b"COM", "entry 0's type must be COM");
    // 2K blocks, linear from block 16: PIP.COM (the first tool, 7424 bytes)
    // sits at byte 16*2048 = 32768, byte-identical to the reference file.
    let pip = std::fs::read("../cpm/tools/PIP.COM").expect("reference PIP.COM");
    assert_eq!(
        &img[32768..32768 + pip.len()],
        &pip[..],
        "PIP.COM's data must sit at block 16 (byte 32768), linear"
    );
    let _ = Path::new(&hd);
}

/// An image of any other size: one line on stderr, exit 1, no panic — on
/// every disk command (GOAL: "an image of any other size gives a one-line
/// error").
#[test]
fn wrong_size_is_a_one_line_error_on_disk_commands() {
    let d = tmp_dir("bad");
    let bad = d.join("bad.img");
    std::fs::write(&bad, vec![0u8; 1000]).expect("write bad image");
    let bad_s = bad.to_str().unwrap().to_string();
    let src = PathBuf::from("../cpm/tools/DUMP.COM"); // a real host file to put
    let src_s = src.to_str().unwrap().to_string();
    let cmds: [Vec<&str>; 3] = [
        vec!["disk", "ls", &bad_s],
        vec!["disk", "put", &bad_s, &src_s],
        vec!["disk", "get", &bad_s, "PIP.COM"],
    ];
    for cmd in cmds {
        let (ok, out, err) = i8080(&cmd);
        let what = cmd.join(" ");
        assert!(!ok, "{what}: a wrong-size image must exit 1");
        assert!(out.is_empty(), "{what}: stdout must stay empty on error");
        assert!(
            !err.to_lowercase().contains("panic"),
            "{what}: never a panic: {err:?}"
        );
        assert_eq!(
            err.trim().lines().count(),
            1,
            "{what}: exactly one line on stderr, got: {err:?}"
        );
    }
}

/// The 8" kind keeps working (regression: the size dispatch must not break
/// the old image).
#[test]
fn floppy_image_still_lists_the_tools() {
    let d = tmp_dir("fd");
    let img = d.join("cpm.img");
    let img_s = img.to_str().unwrap().to_string();
    let (ok, _out, err) = i8080(&["mkdisk", "--force", &img_s]);
    assert!(ok, "mkdisk must still work: {err}");
    assert_eq!(std::fs::metadata(&img).expect("image").len(), 256_256);
    let (ok, out, err) = i8080(&["disk", "ls", &img_s]);
    assert!(ok, "disk ls on the 8\" image must exit 0: {err}");
    assert!(
        out.lines().any(|l| l == "PIP.COM"),
        "disk ls must still list PIP.COM on the 8\" image, got: {out:?}"
    );
}
