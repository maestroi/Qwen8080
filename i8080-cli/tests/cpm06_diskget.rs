//! M6 ground truth: `i8080 disk get <img> <file> [-o out]` extracts a file
//! from a CP/M 2.2 image back to the host (ACCEPTANCE.md M6 — the gate
//! `checks/cpm06.sh` needs it to pull the produced DUMP.COM off the image
//! after `ASM DUMP` / `LOAD DUMP`). Ground truth is the host file's own
//! bytes and the committed cpm/tools/*.COM bytes — never this program's
//! output: put -> get round-trips exactly, a fresh mkdisk image yields the
//! committed tool byte-identically, names match case-insensitively (CP/M
//! uppercases), and every failure is one line on stderr, exit 1, no panic.
//! Run against the real binary, so the test fails on a product without
//! `disk get` (unknown subcommand -> one-line error, exit 1) for a real
//! reason, not a compile error.

use std::path::{Path, PathBuf};
use std::process::Command;

fn i8080(args: &[&str], dir: &Path) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_i8080"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("failed to run the i8080 binary");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn scratch(tag: &str) -> PathBuf {
    // A fresh per-test directory under the temp dir (CI has no /tmp/opencode).
    let dir = std::env::temp_dir().join(format!("i8080-cpm06-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A fresh mkdisk image via the real binary.
fn make_image(tag: &str) -> (PathBuf, PathBuf) {
    let dir = scratch(tag);
    let img = dir.join("cpm06.img");
    let _ = std::fs::remove_file(&img);
    let (rc, _o, err) = i8080(&["mkdisk", img.to_str().unwrap()], &dir);
    assert_eq!(rc, 0, "mkdisk fixture failed: {err}");
    (dir, img)
}

fn put(img: &Path, files: &[&Path], dir: &Path) -> (i32, String, String) {
    let mut args = vec!["disk", "put", img.to_str().unwrap()];
    args.extend(files.iter().map(|f| f.to_str().unwrap()));
    i8080(&args, dir)
}

fn get(img: &Path, file: &str, out: &Path, dir: &Path) -> (i32, String, String) {
    i8080(
        &[
            "disk",
            "get",
            img.to_str().unwrap(),
            file,
            "-o",
            out.to_str().unwrap(),
        ],
        dir,
    )
}

/// The committed tool bytes — ground truth independent of this program.
fn tool(name: &str) -> Vec<u8> {
    std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("cpm")
            .join("tools")
            .join(name),
    )
    .unwrap()
}

#[test]
fn get_extracts_a_put_file_byte_identically() {
    let (dir, img) = make_image("roundtrip");
    let f = dir.join("PROG.COM");
    // Multi-block (2048 bytes = 2 blocks) with a non-contiguous pattern, so
    // the block map and the arecord skew are both exercised. The output is
    // record-aligned (rc*128 bytes, the directory stores no finer length);
    // an exact-multiple file round-trips byte-identically.
    let data: Vec<u8> = (0..2048u32).map(|i| (i * 7 % 251) as u8).collect();
    std::fs::write(&f, &data).unwrap();
    let (rc, _o, err) = put(&img, &[f.as_path()], &dir);
    assert_eq!(rc, 0, "disk put exited {rc}: {err}");

    let out = dir.join("out.bin");
    let (rc, _o, err) = get(&img, "PROG.COM", &out, &dir);
    assert_eq!(rc, 0, "disk get exited {rc}: {err}");
    assert_eq!(
        std::fs::read(&out).unwrap(),
        data,
        "the extracted file differs from what was put"
    );
}

#[test]
fn get_is_record_aligned_with_zero_padding_past_the_file() {
    // The directory stores a record count, no finer length: get returns
    // rc*128 bytes — the file's bytes, then zero padding to the record edge.
    let (dir, img) = make_image("padding");
    let f = dir.join("SMALL.COM");
    let data: Vec<u8> = (0..2000u32).map(|i| (i % 251) as u8).collect();
    std::fs::write(&f, &data).unwrap();
    let (rc, _o, err) = put(&img, &[f.as_path()], &dir);
    assert_eq!(rc, 0, "disk put exited {rc}: {err}");
    let out = dir.join("out.bin");
    let (rc, _o, err) = get(&img, "SMALL.COM", &out, &dir);
    assert_eq!(rc, 0, "disk get exited {rc}: {err}");
    let got = std::fs::read(&out).unwrap();
    assert_eq!(got.len(), 2048, "want 16 records (2048), got {}", got.len());
    assert_eq!(&got[..2000], &data[..], "the file's bytes changed");
    assert!(got[2000..].iter().all(|b| *b == 0), "padding not zeros");
}

#[test]
fn get_yields_the_committed_tool_from_a_fresh_image() {
    let (dir, img) = make_image("tool");
    let dump = tool("DUMP.COM");
    let out = dir.join("dump-got.com");
    let (rc, _o, err) = get(&img, "DUMP.COM", &out, &dir);
    assert_eq!(rc, 0, "disk get DUMP.COM exited {rc}: {err}");
    assert_eq!(
        std::fs::read(&out).unwrap(),
        dump,
        "extracted DUMP.COM differs from the committed tool"
    );
}

#[test]
fn get_matches_the_name_case_insensitively() {
    let (dir, img) = make_image("case");
    let dump = tool("PIP.COM");
    let out = dir.join("pip-got.com");
    let (rc, _o, err) = get(&img, "pip.com", &out, &dir);
    assert_eq!(rc, 0, "lowercase name exited {rc}: {err}");
    assert_eq!(std::fs::read(&out).unwrap(), dump, "pip.com != PIP.COM");
}

#[test]
fn get_without_o_writes_the_normalized_name_in_the_cwd() {
    let (dir, img) = make_image("defaultname");
    let dump = tool("STAT.COM");
    let (rc, _o, err) = i8080(&["disk", "get", img.to_str().unwrap(), "STAT.COM"], &dir);
    assert_eq!(rc, 0, "disk get without -o exited {rc}: {err}");
    let got = std::fs::read(dir.join("STAT.COM")).unwrap();
    assert_eq!(got, dump, "default-named output differs from the tool");
}

#[test]
fn get_of_a_missing_file_is_a_one_line_error() {
    let (dir, img) = make_image("nofile");
    let out = dir.join("out.bin");
    let (rc, _o, err) = get(&img, "NO-SUCH.COM", &out, &dir);
    assert_eq!(rc, 1, "a missing file must exit 1, got {rc}");
    assert_eq!(err.lines().count(), 1, "exactly one line: {err}");
    assert!(err.contains("NO-SUCH.COM"), "{err}");
    assert!(!out.exists(), "a failed get must not write an output file");
}

#[test]
fn get_of_a_missing_image_is_a_one_line_error() {
    let dir = scratch("noimg");
    let img = dir.join("no-such-cpm06.img");
    let _ = std::fs::remove_file(&img);
    let out = dir.join("out.bin");
    let (rc, _o, err) = get(&img, "DUMP.COM", &out, &dir);
    assert_eq!(rc, 1, "a missing image must exit 1, got {rc}");
    assert_eq!(err.lines().count(), 1, "exactly one line: {err}");
    assert!(
        !err.to_ascii_lowercase().contains("panic"),
        "never a panic: {err}"
    );
}
