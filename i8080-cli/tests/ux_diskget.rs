//! M8 fix item: `disk get` gives back a file's bytes, not padded bytes.
//! A host text file round-trips through put/get so `diff` against the host
//! copy is clean, while a padded binary's get stays byte-identical. Ground
//! truth is the host input bytes and the committed cpm/tools/*.COM bytes —
//! never this program's output. Entries written by real CP/M (ED/LOAD via
//! BDOS zero the reserved bytes 13-14) stay record-aligned, the way real
//! PIP copies: rc*128 bytes. Run against the real binary.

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
    let dir = std::env::temp_dir().join(format!("i8080-uxget-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn make_image(tag: &str) -> (PathBuf, PathBuf) {
    let dir = scratch(tag);
    let img = dir.join("uxget.img");
    let _ = std::fs::remove_file(&img);
    let (rc, _o, err) = i8080(&["mkdisk", img.to_str().unwrap()], &dir);
    assert_eq!(rc, 0, "mkdisk fixture failed: {err}");
    (dir, img)
}

fn put(img: &Path, f: &Path, dir: &Path) {
    let (rc, _o, err) = i8080(
        &["disk", "put", img.to_str().unwrap(), f.to_str().unwrap()],
        dir,
    );
    assert_eq!(rc, 0, "disk put exited {rc}: {err}");
}

fn get(img: &Path, file: &str, out: &Path, dir: &Path) -> Vec<u8> {
    let (rc, _o, err) = i8080(
        &[
            "disk",
            "get",
            img.to_str().unwrap(),
            file,
            "-o",
            out.to_str().unwrap(),
        ],
        dir,
    );
    assert_eq!(rc, 0, "disk get exited {rc}: {err}");
    std::fs::read(out).unwrap()
}

/// A host text file round-trips exactly: diff against the host copy is clean.
#[test]
fn text_roundtrips_exactly() {
    let (dir, img) = make_image("text");
    let data = b"Host line one.\nHost line two.\n".to_vec();
    let f = dir.join("UXGET.TXT");
    std::fs::write(&f, &data).unwrap();
    put(&img, &f, &dir);
    let got = get(&img, "UXGET.TXT", &dir.join("got.txt"), &dir);
    assert_eq!(
        got,
        data,
        "text file did not round-trip (got {} bytes, want {})",
        got.len(),
        data.len()
    );
}

/// A padded binary (record-multiple size ending in zeros, like the reference
/// TST8080.COM) stays byte-identical through put/get.
#[test]
fn padded_binary_stays_byte_identical() {
    let (dir, img) = make_image("padded");
    let mut data: Vec<u8> = (0..1436u32).map(|i| (i % 251) as u8).collect();
    data.extend(vec![0u8; 100]); // pad to 1536 = 12*128
    let f = dir.join("PAD.COM");
    std::fs::write(&f, &data).unwrap();
    put(&img, &f, &dir);
    let got = get(&img, "PAD.COM", &dir.join("got.com"), &dir);
    assert_eq!(got, data, "padded binary changed through put/get");
}

/// A binary whose tail is zeros but whose size is not a record multiple also
/// round-trips exactly — the stored length, not the record count, decides.
#[test]
fn trailing_zero_binary_roundtrips_exactly() {
    let (dir, img) = make_image("zeros");
    let mut data: Vec<u8> = (0..200u32).map(|i| (i * 7 % 251) as u8).collect();
    data.extend(vec![0u8; 100]); // 300 bytes, tail zeros
    let f = dir.join("ZER.BIN");
    std::fs::write(&f, &data).unwrap();
    put(&img, &f, &dir);
    let got = get(&img, "ZER.BIN", &dir.join("got.bin"), &dir);
    assert_eq!(
        got,
        data,
        "zero-tailed binary changed (got {} bytes, want {})",
        got.len(),
        data.len()
    );
}

/// The committed tools (exact record multiples, mkdisk entries unchanged)
/// still come off a fresh image byte-identically.
#[test]
fn fresh_image_tool_still_identical() {
    let (dir, img) = make_image("tool");
    let dump = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("cpm")
            .join("tools")
            .join("DUMP.COM"),
    )
    .unwrap();
    let got = get(&img, "DUMP.COM", &dir.join("dump.com"), &dir);
    assert_eq!(got, dump, "DUMP.COM differs from the committed tool");
}

/// An entry written by real CP/M (reserved bytes 13-14 zeroed, as BDOS fnew
/// leaves them) stays record-aligned rc*128 — the real PIP copy behaviour —
/// while the image is never modified by get.
#[test]
fn foreign_entry_stays_record_aligned() {
    const TRANS: [u8; 26] = [
        1, 7, 13, 19, 25, 5, 11, 17, 23, 3, 9, 15, 21, 2, 8, 14, 20, 26, 6, 12, 18, 24, 4, 10, 16,
        22,
    ];
    let (dir, img) = make_image("foreign");
    let data = b"HELLO\r\n".to_vec();
    let f = dir.join("FOR.TXT");
    std::fs::write(&f, &data).unwrap();
    put(&img, &f, &dir);
    // Find the entry by name and zero its reserved length bytes 13-14, the
    // way a guest-written (ED/LOAD) entry looks after BDOS fnew.
    let mut img_bytes = std::fs::read(&img).unwrap();
    let mut found = None;
    for i in 0..64 {
        let off = (2 * 26 + TRANS[i / 4] as usize - 1) * 128 + (i % 4) * 32;
        if &img_bytes[off + 1..off + 4] == b"FOR" && &img_bytes[off + 9..off + 12] == b"TXT" {
            found = Some(off);
            break;
        }
    }
    let off = found.expect("FOR.TXT not in the directory");
    img_bytes[off + 13] = 0;
    img_bytes[off + 14] = 0;
    // The record tail: `disk put` tail-fills with 0x1A (CP/M's EOF
    // character — M5a-6), but a guest's fnew+write record on a fresh disk
    // leaves zeros behind the text. Zero the tail so the entry simulates
    // that guest record — get's trailing-1Ah strip (ED's <ENDFILE>
    // padding) must not fire here; this test is about record alignment.
    let rec = img_bytes
        .windows(9)
        .position(|w| w == b"HELLO\r\n\x1a\x1a")
        .expect("FOR.TXT's record");
    for b in &mut img_bytes[rec + 7..rec + 128] {
        *b = 0;
    }
    std::fs::write(&img, &img_bytes).unwrap();
    let got = get(&img, "FOR.TXT", &dir.join("got.txt"), &dir);
    assert_eq!(
        got.len(),
        128,
        "a foreign entry stays record-aligned: {} bytes",
        got.len()
    );
    assert_eq!(&got[..7], &data[..], "the file's bytes changed");
    assert!(got[7..].iter().all(|b| *b == 0), "padding not zeros");
}
