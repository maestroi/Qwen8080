//! M5a: HI-TECH C on the hard disk — `disk put` must store the compiler's
//! files where the guest BDOS can read them back. The 4 MB image's
//! directory map is in double mode: maxall 2039 >= 256 makes OS3BDOS's
//! `selectdisk` clear `single`, and `getdm` then reads the 16-byte map as
//! eight little-endian word entries (one per 2K block — eight blocks = 16K
//! per extent); a file larger than one extent spans consecutive directory
//! entries with extent numbers (`open$reel`). Ground truth: cpm/OS3BDOS.ASM
//! (getdm / dm$position / open$reel) and the reference dist's own sizes
//! (LIBC.LIB 85,376 B = 42 blocks — more than one extent).
//!
//! Red on the old code for two real reasons: a 40K put is refused
//! ("more than one extent (32768), not supported"), and a small put's
//! single-byte map reads back as garbage words, so the guest's TYPE never
//! shows the marker.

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
    let path = std::env::temp_dir().join(format!("i8080-m5a-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&path).expect("create temp dir");
    path
}

/// One HD directory entry, parsed by the test's own reader (OS3BDOS's entry
/// layout: byte 0 disk/user, 1-8 name, 9-11 type, 12 extent, 13 ubytes,
/// 14 modnum, 15 reccnt, 16-31 map) — never the project's disk.rs.
struct Entry {
    extent: u8,
    reccnt: u8,
    ubytes: u8,
    map: [u8; 16],
}

fn entries_named(img: &[u8], name: [u8; 8], ext: [u8; 3]) -> Vec<Entry> {
    (0..1024)
        .filter(|i| {
            img[i * 32] != 0xE5
                && img[i * 32 + 1..i * 32 + 9] == name
                && img[i * 32 + 9..i * 32 + 12] == ext
        })
        .map(|i| Entry {
            extent: img[i * 32 + 12],
            reccnt: img[i * 32 + 15],
            ubytes: img[i * 32 + 13],
            map: img[i * 32 + 16..i * 32 + 32].try_into().unwrap(),
        })
        .collect()
}

/// The double-mode map: eight little-endian word entries.
fn words(map: &[u8; 16]) -> Vec<u16> {
    (0..8)
        .map(|j| u16::from_le_bytes([map[2 * j], map[2 * j + 1]]))
        .collect()
}

/// A 40,000-byte file: 313 records = 3 extents (128+128+57) of the 8-block
/// HD extent — more than the old one-extent put allowed.
fn big_text() -> Vec<u8> {
    let mut data = Vec::new();
    while data.len() < 40_000 {
        data.extend_from_slice(
            format!("line {:05} padding padding padding padding\n", data.len()).as_bytes(),
        );
    }
    data.truncate(40_000);
    data
}

/// The image stores the multi-extent file as consecutive extent entries
/// with word maps, and `disk get` gives the bytes back.
#[test]
fn hd_put_multextent_file_stores_word_maps() {
    let d = tmp_dir("extent");
    let hd = d.join("hd.img");
    let (rc, _o, err) = i8080(&["mkdisk", "--hd", hd.to_str().unwrap()]);
    assert_eq!(rc, 0, "mkdisk --hd failed: {err}");
    let data = big_text();
    let big = d.join("BIG.TXT");
    std::fs::write(&big, &data).unwrap();
    let (rc, _o, err) = i8080(&["disk", "put", hd.to_str().unwrap(), big.to_str().unwrap()]);
    assert_eq!(rc, 0, "disk put of the 40K file failed: {err}");

    // Independent read-back: three entries, extents 0/1/2, record counts
    // 128/128/57, the last extent's ubytes pinning the tail, word maps in
    // range, and the file's bytes at the mapped blocks (block b at 2048*b).
    let img = std::fs::read(&hd).unwrap();
    let ents = entries_named(&img, *b"BIG     ", *b"TXT");
    assert_eq!(
        ents.len(),
        3,
        "BIG.TXT is not three extent entries (got {})",
        ents.len()
    );
    assert_eq!(
        (ents[0].extent, ents[1].extent, ents[2].extent),
        (0, 1, 2),
        "the extents are not numbered 0/1/2: {:?}",
        ents.iter().map(|e| e.extent).collect::<Vec<_>>()
    );
    assert_eq!(
        (ents[0].reccnt, ents[1].reccnt, ents[2].reccnt),
        (0x80, 0x80, 57),
        "record counts are not 128/128/57: {:?}",
        ents.iter().map(|e| e.reccnt).collect::<Vec<_>>()
    );
    assert_eq!(
        ents[2].ubytes,
        (40_000 & 0x7f) as u8,
        "the last extent's ubytes do not pin the tail length"
    );
    for (e, ent) in ents.iter().enumerate() {
        let start = e * 16_384;
        let len = (data.len() - start).min(16_384);
        let nblocks = len.div_ceil(2048);
        let ws = words(&ent.map);
        for (j, &w) in ws.iter().take(nblocks).enumerate() {
            assert!(
                (16..2040).contains(&(w as usize)),
                "extent {e} block {j} = {w} is outside the data area (16..2039)"
            );
            let off = start + j * 2048;
            let slice = &data[off..off + 2048.min(len - j * 2048)];
            assert_eq!(
                &img[2048 * w as usize..][..slice.len()],
                slice,
                "extent {e} block {j} (image block {w}) does not hold the file bytes"
            );
        }
        for &w in &ws[nblocks..] {
            assert_eq!(w, 0, "extent {e} has a map entry past its {nblocks} blocks");
        }
    }

    // `disk get` follows the extent chain and gives the file back whole.
    let got = d.join("GOT.TXT");
    let (rc, _o, err) = i8080(&[
        "disk",
        "get",
        hd.to_str().unwrap(),
        "BIG.TXT",
        "-o",
        got.to_str().unwrap(),
    ]);
    assert_eq!(rc, 0, "disk get failed: {err}");
    assert_eq!(
        std::fs::read(&got).unwrap(),
        data,
        "disk get did not give the multi-extent file back byte-identically"
    );
}

/// The guest BDOS reads a put file back: a single-extent file (the old put
/// wrote it with single-byte map entries the double-mode BDOS reads as
/// garbage words) and a multi-extent file with its marker past the 16K
/// first extent — `TYPE` at `A>` must show both markers.
#[test]
fn hd_put_files_are_readable_by_the_guest() {
    let d = tmp_dir("type");
    let hd = d.join("hd.img");
    let (rc, _o, err) = i8080(&["mkdisk", "--hd", hd.to_str().unwrap()]);
    assert_eq!(rc, 0, "mkdisk --hd failed: {err}");
    let small = d.join("SMALL.TXT");
    std::fs::write(&small, "M5ASMALL-5821\n").unwrap();
    let mut big = String::new();
    for i in 0..1000 {
        big += &format!("line {i:04} padding padding padding padding\n");
    }
    big = big.replacen("line 0500 ", "M5ABIG-9043 line 0500 ", 1);
    let big2 = d.join("BIG2.TXT");
    std::fs::write(&big2, big.as_bytes()).unwrap();
    let (rc, _o, err) = i8080(&[
        "disk",
        "put",
        hd.to_str().unwrap(),
        small.to_str().unwrap(),
        big2.to_str().unwrap(),
    ]);
    assert_eq!(rc, 0, "disk put failed: {err}");

    let keys = d.join("keys");
    std::fs::write(
        &keys,
        "100 TYPE SMALL.TXT\n100 \n100 TYPE BIG2.TXT\n100 \n100 ^]\n",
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
    ]);
    assert_eq!(rc, 0, "boot exited {rc}; stderr: {err}\nstdout: {out}");
    assert!(
        out.contains("M5ASMALL-5821"),
        "TYPE of the single-extent file shows no marker (the guest cannot read the put map); stdout: {}",
        &out[..out.len().min(2000)]
    );
    assert!(
        out.contains("M5ABIG-9043"),
        "TYPE of the multi-extent file shows no marker past the first extent; stdout: {}",
        &out[..out.len().min(2000)]
    );
}
