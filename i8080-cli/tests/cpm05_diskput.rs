//! M5 ground truth: `i8080 disk put <img> <file>...` stores host files in a
//! CP/M 2.2 image so they run from the A> prompt (ACCEPTANCE.md M5, GOAL.md
//! outcome 4). Ground truth is the host file's own bytes plus the image
//! layout every reference agrees on (DRI OS3BDOS entry constants, the real
//! 22srcimg disks, checks/cpm03_image.py's independent reader): directory at
//! track 2 stored skewed like all data, entry i at logical sector i//4 byte
//! (i%4)*32 — byte 0 disk/user 00h, name 1-8 space-padded, type 9-11,
//! extent 12, reccnt 15 = ceil(len/128), 16-block map from block 2 (the
//! directory owns blocks 0-1), empty marker 0E5h; data block b holds
//! arecords 8b..8b+7, arecord r at track 2+r/26 logical r%26 (8" skew).
//! Run against the real binary (the product surface checks/cpm05.sh
//! measures), so the test fails on a product without `disk` (unknown command
//! -> usage block, exit 1) for a real reason, not a compile error.

use std::path::{Path, PathBuf};
use std::process::Command;

const SPT: usize = 26;
const SECS: usize = 128;
/// The 8" skew table (1-based physical sectors), GOAL.md / CBIOS.ASM.
const TRANS: [u8; 26] = [
    1, 7, 13, 19, 25, 5, 11, 17, 23, 3, 9, 15, 21, 2, 8, 14, 20, 26, 6, 12, 18, 24, 4, 10, 16, 22,
];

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

fn scratch(tag: &str) -> PathBuf {
    // A fresh per-test directory under the temp dir (CI has no /tmp/opencode).
    let dir = std::env::temp_dir().join(format!("i8080-cpm05-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Image offset of logical sector `l` (0-based) on track `t` (skew applied).
fn phys_off(t: usize, l: usize) -> usize {
    (t * SPT + TRANS[l] as usize - 1) * SECS
}

/// Image offset of data-area arecord `r` (arecord 0 = track 2 logical 0).
fn data_off(r: usize) -> usize {
    phys_off(2 + r / SPT, r % SPT)
}

/// Image offset of directory entry `i` (0..64).
fn entry_off(i: usize) -> usize {
    phys_off(2, i / 4) + (i % 4) * 32
}

/// A fresh mkdisk image via the real binary.
fn make_image(tag: &str) -> PathBuf {
    let dir = scratch(tag);
    let img = dir.join("cpm05.img");
    let _ = std::fs::remove_file(&img);
    let (rc, _o, err) = i8080(&["mkdisk", img.to_str().unwrap()]);
    assert_eq!(rc, 0, "mkdisk fixture failed: {err}");
    img
}

fn put(img: &Path, files: &[&Path]) -> (i32, String, String) {
    let mut args = vec!["disk", "put", img.to_str().unwrap()];
    args.extend(files.iter().map(|f| f.to_str().unwrap()));
    i8080(&args)
}

/// The directory entry of `name` (space-padded 8-char), or None.
fn find_entry(img: &[u8], name: &str) -> Option<(usize, Vec<u8>)> {
    let want: Vec<u8> = {
        let mut n = name.as_bytes().to_vec();
        n.resize(8, b' ');
        n
    };
    for i in 0..64 {
        let o = entry_off(i);
        if img[o] != 0xE5 && img[o + 1..o + 9] == want[..] {
            return Some((i, img[o..o + 32].to_vec()));
        }
    }
    None
}

/// Assert entry `e` describes `data` as a CP/M file and its mapped blocks
/// hold exactly `data` (arecord 8b+j//128 per block b).
fn assert_entry_and_data(img: &[u8], e: &[u8], name: &str, ext: &str, data: &[u8]) {
    let want_name: Vec<u8> = {
        let mut n = name.as_bytes().to_vec();
        n.resize(8, b' ');
        n
    };
    let mut want_ext = [b' '; 3];
    want_ext.copy_from_slice(&ext.as_bytes()[..ext.len().min(3)]);
    let rc = data.len().div_ceil(SECS) as u8;
    let blocks = data.len().div_ceil(1024);
    assert_eq!(e[0], 0, "{name}: disk/user byte {}, want 0", e[0]);
    assert_eq!(&e[1..9], &want_name[..], "{name}: name field");
    assert_eq!(&e[9..12], &want_ext, "{name}: extension");
    // put pins the file's length mod 128 in byte 13 (the ubytes field BDOS's
    // search skips); a whole number of records pins as 0x80. Bytes 14-15 stay
    // real CP/M's (modnum 0, reccnt).
    let want_b13 = if data.len().is_multiple_of(SECS) {
        0x80
    } else {
        (data.len() & 0x7F) as u8
    };
    assert_eq!(
        &e[12..16],
        &[0, want_b13, 0, rc][..],
        "{name}: EX/len-pin/modnum/reccnt {:?}, want [0 {want_b13} 0 {rc}]",
        &e[12..16],
    );
    let mut map = [0u8; 16];
    map.copy_from_slice(&e[16..32]);
    assert!(
        map[..blocks].iter().all(|b| *b >= 2),
        "{name}: map block below 2 (the directory owns 0-1): {map:?}"
    );
    assert!(
        map[blocks..].iter().all(|b| *b == 0),
        "{name}: map past {blocks} blocks not zero: {map:?}"
    );
    for (j, &b) in data.iter().enumerate() {
        let blk = map[j / 1024] as usize;
        let off = data_off(blk * 8 + (j % 1024) / SECS) + j % SECS;
        assert_eq!(img[off], b, "{name}: byte {j} at block {blk} differs");
    }
}

#[test]
fn put_stores_the_files_bytes_and_a_consistent_directory_entry() {
    let img = make_image("store");
    let dir = scratch("store");
    let f1 = dir.join("PROG1.COM");
    let f2 = dir.join("PROG2.COM");
    let d1: Vec<u8> = (0..300u32).map(|i| (i % 251) as u8).collect();
    let d2: Vec<u8> = (0..2000u32).map(|i| (i % 199) as u8).collect();
    std::fs::write(&f1, &d1).unwrap();
    std::fs::write(&f2, &d2).unwrap();

    let (rc, _o, err) = put(&img, &[f1.as_path(), f2.as_path()]);
    assert_eq!(rc, 0, "disk put of two files exited {rc}: {err}");

    let bytes = std::fs::read(&img).unwrap();
    assert_eq!(bytes.len(), 256_256, "put changed the image size");
    let (_, e1) = find_entry(&bytes, "PROG1").expect("PROG1 has no directory entry");
    let (_, e2) = find_entry(&bytes, "PROG2").expect("PROG2 has no directory entry");
    assert_entry_and_data(&bytes, &e1, "PROG1", "COM", &d1);
    assert_entry_and_data(&bytes, &e2, "PROG2", "COM", &d2);
    // The two files do not share a block.
    let blocks = |e: &Vec<u8>| -> Vec<u8> {
        let b = e.len().div_ceil(1024);
        e[16..16 + b].to_vec()
    };
    assert!(
        blocks(&e1).iter().all(|b| !blocks(&e2).contains(b)),
        "the two files share a data block"
    );
    // mkdisk's own tools are untouched: PIP's entry and data survive the put.
    let (_, pip) = find_entry(&bytes, "PIP").expect("PIP entry gone");
    assert_eq!(pip[1..9], *b"PIP     ", "PIP entry damaged");
    let pip_com = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("cpm")
            .join("tools")
            .join("PIP.COM"),
    )
    .unwrap();
    assert_entry_and_data(&bytes, &pip, "PIP", "COM", &pip_com);
}

#[test]
fn put_of_an_existing_name_replaces_the_file() {
    let img = make_image("replace");
    let dir = scratch("replace");
    let f = dir.join("AGAIN.COM");
    std::fs::write(&f, b"first version").unwrap();
    let (rc, _o, err) = put(&img, &[f.as_path()]);
    assert_eq!(rc, 0, "first put exited {rc}: {err}");
    std::fs::write(&f, b"second, longer version now").unwrap();
    let (rc, _o, err) = put(&img, &[f.as_path()]);
    assert_eq!(rc, 0, "second put exited {rc}: {err}");

    let bytes = std::fs::read(&img).unwrap();
    let matches: Vec<_> = (0..64)
        .filter(|i| {
            let o = entry_off(*i);
            bytes[o] != 0xE5 && bytes[o + 1..o + 9] == *b"AGAIN   "
        })
        .collect();
    assert_eq!(matches.len(), 1, "AGAIN must have exactly one entry");
    let o = entry_off(matches[0]);
    assert_entry_and_data(
        &bytes,
        &bytes[o..o + 32],
        "AGAIN",
        "COM",
        b"second, longer version now",
    );
}

#[test]
fn put_missing_file_is_a_one_line_error() {
    let img = make_image("missing");
    let dir = scratch("missing");
    let gone = dir.join("NO-SUCH-FILE.COM");
    let (rc, _o, err) = put(&img, &[gone.as_path()]);
    assert_eq!(rc, 1, "a missing file must exit 1, got {rc}");
    assert_eq!(err.lines().count(), 1, "exactly one line: {err}");
    assert!(err.contains("NO-SUCH-FILE.COM"), "{err}");
}

#[test]
fn put_missing_image_is_a_one_line_error() {
    let dir = scratch("noimg");
    let img = dir.join("no-such-cpm05.img");
    let _ = std::fs::remove_file(&img);
    let f = dir.join("ANY.COM");
    std::fs::write(&f, b"x").unwrap();
    let (rc, _o, err) = put(&img, &[f.as_path()]);
    assert_eq!(rc, 1, "a missing image must exit 1, got {rc}");
    assert_eq!(err.lines().count(), 1, "exactly one line: {err}");
    assert!(
        !err.to_ascii_lowercase().contains("panic"),
        "never a panic: {err}"
    );
}

#[test]
fn put_oversize_file_is_a_one_line_error() {
    let img = make_image("oversize");
    let dir = scratch("oversize");
    let big = dir.join("HUGE.COM");
    // 300,000 bytes > the 243-block (248,832-byte) data area minus the tools.
    std::fs::write(&big, vec![0x41; 300_000]).unwrap();
    let (rc, _o, err) = put(&img, &[big.as_path()]);
    assert_eq!(rc, 1, "an oversize file must exit 1, got {rc}");
    assert_eq!(err.lines().count(), 1, "exactly one line: {err}");
}

#[test]
fn tst8080_runs_from_the_prompt_after_disk_put() {
    // The reference program (fetched from altairclone.com; CI downloads it).
    let tst = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("fixtures")
        .join("TST8080.COM");
    if !tst.exists() {
        eprintln!("skip: fixtures/TST8080.COM not fetched (see REFERENCES.md)");
        return;
    }
    let dir = scratch("tst8080");
    let img = dir.join("tst8080.img");
    let _ = std::fs::remove_file(&img);
    let (rc, _o, err) = i8080(&["mkdisk", img.to_str().unwrap()]);
    assert_eq!(rc, 0, "mkdisk fixture failed: {err}");
    let (rc, _o, err) = put(&img, &[tst.as_path()]);
    assert_eq!(rc, 0, "disk put TST8080.COM exited {rc}: {err}");

    let keys = dir.join("keys.txt");
    std::fs::write(&keys, "100 TST8080\n100 \n").unwrap();
    let (rc, out, err) = i8080(&[
        "boot",
        "--headless",
        "--keys",
        keys.to_str().unwrap(),
        "--until",
        "A>",
        img.to_str().unwrap(),
    ]);
    assert_eq!(rc, 0, "headless run exited {rc}; stderr: {err}");
    assert!(
        out.contains("CPU IS OPERATIONAL"),
        "TST8080 did not print its verdict; stdout: {out}"
    );
    assert!(
        out.matches("A>").count() >= 2,
        "no return to the prompt after TST8080; stdout: {out}"
    );
}
