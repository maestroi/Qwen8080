//! The fix item (PLAN §7): `disk get` of an ED-written file gives the typed
//! text with no ^Z record padding — GOAL 6's ED-then-get workflow diffs clean
//! against the host copy. Reference: DRI ED's FINIS (ED.PLM) pads the last
//! record with ENDFILE (1Ah) up to the record boundary, and BDOS's close never
//! copies ED's DFUB count to the directory (observed: the entry keeps byte 13
//! = 0, reccnt = record count), so an ED-written entry is unpinned and get
//! must strip the trailing 1Ah run. Entries this tool pinned stay byte-exact —
//! put pins a 128-multiple with byte 13 = 0x80, and mkdisk pins its tools the
//! same way (ED/LOAD/STAT/SUBMIT.COM end in a real 1Ah byte that get must not
//! strip).
//!
//! Ground truth: the real DRI ED.COM (the reference editor) run through this
//! emulator, the host bytes put in, and the committed cpm/tools/*.COM bytes —
//! never this program's own output.

use i8080_cli::boot::{run_headless, BootMachine, Key};
use i8080_cli::disk::{get_file, put_files};
use std::path::{Path, PathBuf};

fn image(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("opencode-fix-ed-get-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join(name);
    std::fs::write(&p, i8080_cli::mkdisk::build_image()).unwrap();
    p
}

fn enter() -> Key {
    (1, vec![0x0D])
}
fn txt(s: &str) -> Key {
    (1, s.as_bytes().to_vec())
}

/// Boot the image, play `keys`, then extract `file` with the library's own
/// `get_file` — the same code path `i8080 disk get` runs.
fn ed_then_get(img: &Path, keys: &[Key], file: &str) -> Vec<u8> {
    let mut m = BootMachine::new(img, None).unwrap();
    let mut out: Vec<u8> = Vec::new();
    run_headless(&mut m, None, keys, &mut out).expect("headless run");
    let out_file = img.with_extension("got");
    get_file(img, Path::new(file), Some(&out_file)).unwrap();
    std::fs::read(&out_file).unwrap()
}

/// GOAL 6's play, byte for byte: ED G.TXT, `i`, type a line, ^Z, E+Enter —
/// then `disk get` must give exactly the typed text (lower case `i`: ED
/// stores as typed; the upper-`I` translation is ED's documented reference
/// behaviour, ruled on in NOTES for the typed-case item). E's <cr> is the
/// reference line ending (T3 re-record: the old bare-E + idle-pulse form was
/// the crutch that ran every key typed with a pause as its own command).
#[test]
fn ed_written_file_gets_the_typed_text() {
    let img = image("single.img");
    let keys = vec![
        txt("ED G.TXT"),
        enter(),
        txt("i"),
        txt("line one"),
        (1, vec![0x1A]), // ^Z ends the insert
        txt("E"),
        enter(), // E + its <cr> (T3 re-record)
    ];
    let got = ed_then_get(&img, &keys, "G.TXT");
    assert_eq!(
        got,
        b"line one".to_vec(),
        "ED-written file did not give the typed text (got {} bytes: {:?})",
        got.len(),
        got
    );
}

/// M8's byte-exactness holds for a put file whose length is a multiple of 128
/// and whose tail is a 1Ah run: put pins it (byte 13 = 0x80), so get does not
/// strip the tail as record padding. Ground truth: the host bytes and the
/// directory entry's own pin byte (the same field cpm05 pins).
#[test]
fn put_multiple_of_128_with_1a_tail_stays_byte_identical() {
    let img = image("pinned.img");
    let dir = std::env::temp_dir().join(format!("opencode-fix-ed-get-{}", std::process::id()));
    let f = dir.join("PADDED.BIN");
    let mut data = vec![0x41u8; 255];
    data.push(0x1A); // 256 bytes, one 128-multiple, 1Ah tail
    std::fs::write(&f, &data).unwrap();
    put_files(&img, &[f.as_path()]).unwrap();
    // The entry pins the exact length: 0x80 marks "exact multiple of 128".
    const TRANS: [u8; 26] = [
        1, 7, 13, 19, 25, 5, 11, 17, 23, 3, 9, 15, 21, 2, 8, 14, 20, 26, 6, 12, 18, 24, 4, 10, 16,
        22,
    ];
    let img_b = std::fs::read(&img).unwrap();
    let mut found = None;
    for i in 0..64 {
        let off = (2 * 26 + TRANS[i / 4] as usize - 1) * 128 + (i % 4) * 32;
        if &img_b[off + 1..off + 9] == b"PADDED  " {
            found = Some(img_b[off + 13]);
            break;
        }
    }
    assert_eq!(
        found,
        Some(0x80),
        "a 128-multiple put is not pinned with 0x80"
    );
    let out = dir.join("pinned-got.bin");
    get_file(&img, Path::new("PADDED.BIN"), Some(&out)).unwrap();
    let got = std::fs::read(&out).unwrap();
    assert_eq!(
        got,
        data,
        "pinned 1Ah tail was stripped (got {} bytes)",
        got.len()
    );
}
