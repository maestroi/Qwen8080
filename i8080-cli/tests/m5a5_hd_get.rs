//! M5a-5: HD `disk get` returns every file byte-identical — the M5 gate's
//! first half needs HELLO.COM off the 4 MB image with `i8080 disk get`.
//! Two red-first assertions:
//!
//! 1. Extent order: BDOS reads a file's extents BY EXTENT NUMBER, not by
//!    directory position — OS3BDOS.ASM's `search` (which open$reel calls for
//!    each next extent) scans the whole directory from the start and matches
//!    the FCB's name+ext+extnum field wherever the entry sits, and BDOS's
//!    `make` puts a new extent's entry in the first empty slot — so a
//!    guest-written multi-extent file's extents are SCATTERED across the
//!    directory. `get_file` must walk them in extent-number order (byte 12
//!    of each entry); directory order gives the wrong bytes.
//! 2. Round-trip: every HI-TECH dist file shape — C309-22.COM 26,880 B
//!    (2 extents), CPP 25,984, P1 39,936, CGEN 44,288, OPTIM 28,160, ZAS
//!    37,632, LINQ 30,080, LIBC.LIB 85,376 (6 extents), CRTCPM.OBJ,
//!    $EXEC.COM, the *.H headers and HELLO.C — put onto a fresh `mkdisk
//!    --hd` image then `disk get` back byte-identical, with the directory
//!    structure checked by the test's own reader (OS3BDOS entry layout:
//!    extent numbers 0..n-1, word maps in the data area, bytes at the
//!    mapped blocks) — the 2026-12-15 handoff's "C309-22.COM get empty"
//!    was a name mismatch (the dist's C309-22.COM is installed as C.COM),
//!    this locks the real contract for the name the gate gets.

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
    let path = std::env::temp_dir().join(format!("i8080-m5a5-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&path).expect("create temp dir");
    path
}

/// The deterministic file content the round-trip compares against: the
/// put contract's ground truth is the host input bytes, and the dist shapes
/// below use the real dist's exact sizes (the reference shapes, recorded in
/// m5a_hd_put.rs's header and the dist itself).
fn pattern(len: usize) -> Vec<u8> {
    (0..len).map(|i| ((i * 7 + 3) & 0xff) as u8).collect()
}

/// One HD directory entry the way BDOS writes it: byte 0 disk/user 0,
/// name 1-8 space-padded, type 9-11, extent 12, ubytes 13, modnum 14,
/// reccnt 15, map 16-31 (eight little-endian words). `ubytes` 0 is the
/// guest-written shape (BDOS's close leaves it zeroed).
fn entry_bytes(
    name: &[u8; 8],
    ext: &[u8; 3],
    extent: u8,
    ubytes: u8,
    reccnt: u8,
    blocks: &[u16],
) -> [u8; 32] {
    let mut e = [0u8; 32];
    e[1..9].copy_from_slice(name);
    e[9..12].copy_from_slice(ext);
    e[12] = extent;
    e[13] = ubytes;
    e[15] = reccnt;
    for (j, &b) in blocks.iter().enumerate() {
        e[16 + 2 * j..16 + 2 * j + 2].copy_from_slice(&b.to_le_bytes());
    }
    e
}

fn name8(s: &str) -> [u8; 8] {
    let mut n = [b' '; 8];
    n[..s.len().min(8)].copy_from_slice(&s.as_bytes()[..s.len().min(8)]);
    n
}

fn ext3(s: &str) -> [u8; 3] {
    let mut e = [b' '; 3];
    e[..s.len().min(3)].copy_from_slice(&s.as_bytes()[..s.len().min(3)]);
    e
}

/// Red-first: a guest-written 3-record file whose two extents sit in
/// DIFFERENT, non-adjacent directory slots (extent 1 at slot 500, extent 0
/// at slot 900 — what BDOS's `make`/`search` produce). `disk get` must
/// return extent 0's bytes then extent 1's — the open$reel order, not
/// directory order (old code concatenated the lower slot's extent 1 first).
#[test]
fn hd_get_walks_extents_by_number_not_directory_order() {
    let d = tmp_dir("scatter");
    let hd = d.join("hd.img");
    let (rc, _o, err) = i8080(&["mkdisk", "--hd", hd.to_str().unwrap()]);
    assert_eq!(rc, 0, "mkdisk --hd failed: {err}");
    let mut img = std::fs::read(&hd).unwrap();
    // The fresh --hd image is NOT empty: mkdisk lands the nine DRI tools
    // (directory slots 0..8, their data blocks from 16 up), so the test's
    // file uses empty slots and data-area blocks past the tools. Extent 0:
    // 2 records (256 B) in block 1000 (both records of a 2-record extent
    // sit in one 2K block); extent 1: 1 record (128 B) in block 1001.
    // Guest-shaped: ubytes 0 on both. Extent 1 at the LOWER slot (500),
    // extent 0 at the higher one (900) — directory order ≠ extent order.
    let e0 = pattern(256);
    let e1 = pattern(128);
    let n = name8("SCAT");
    let t = ext3("TST");
    img[900 * 32..900 * 32 + 32].copy_from_slice(&entry_bytes(&n, &t, 0, 0, 2, &[1000]));
    img[500 * 32..500 * 32 + 32].copy_from_slice(&entry_bytes(&n, &t, 1, 0, 1, &[1001]));
    img[2048 * 1000..2048 * 1000 + e0.len()].copy_from_slice(&e0);
    img[2048 * 1001..2048 * 1001 + e1.len()].copy_from_slice(&e1);
    std::fs::write(&hd, img).unwrap();
    let got = d.join("GOT.TXT");
    let (rc, _o, err) = i8080(&[
        "disk",
        "get",
        hd.to_str().unwrap(),
        "SCAT.TST",
        "-o",
        got.to_str().unwrap(),
    ]);
    assert_eq!(rc, 0, "disk get failed: {err}");
    let mut want = e0;
    want.extend_from_slice(&e1);
    assert_eq!(
        std::fs::read(&got).unwrap(),
        want,
        "disk get returned the extents in directory order, not extent-number order (open$reel)"
    );
}

/// The item's round-trip: every dist file shape put in ONE call onto a
/// fresh image, then `disk get` each back byte-identical; the multi-extent
/// ones' directory structure checked by the test's own reader.
#[test]
fn hd_get_every_dist_file_round_trips_byte_identical() {
    let d = tmp_dir("dist");
    let hd = d.join("hd.img");
    let (rc, _o, err) = i8080(&["mkdisk", "--hd", hd.to_str().unwrap()]);
    assert_eq!(rc, 0, "mkdisk --hd failed: {err}");
    // The dist's exact sizes (agn453/HI-TECH-Z80-C dist/), the shapes the
    // M5 gate puts. C309-22.COM keeps its real name here.
    let files: [(&str, usize); 14] = [
        ("C309-22.COM", 26_880),
        ("CPP.COM", 25_984),
        ("P1.COM", 39_936),
        ("CGEN.COM", 44_288),
        ("OPTIM.COM", 28_160),
        ("ZAS.COM", 37_632),
        ("LINQ.COM", 30_080),
        ("LIBC.LIB", 85_376),
        ("CRTCPM.OBJ", 1_152),
        ("$EXEC.COM", 1_152),
        ("HELLO.C", 37),
        ("STDIO.H", 3_604),
        ("LIMITS.H", 763),
        ("BIG.BIN", 131_072), // 8 extents, the >32K multi-extent shape
    ];
    let mut paths: Vec<PathBuf> = Vec::new();
    for (name, len) in &files {
        let p = d.join(name);
        std::fs::write(&p, pattern(*len)).unwrap();
        paths.push(p);
    }
    let mut args: Vec<&str> = vec!["disk", "put", hd.to_str().unwrap()];
    args.extend(paths.iter().map(|p| p.to_str().unwrap()));
    let (rc, _o, err) = i8080(&args);
    assert_eq!(rc, 0, "disk put of the dist files failed: {err}");

    let img = std::fs::read(&hd).unwrap();
    for (name, len) in &files {
        // Round-trip: byte-identical off the image.
        let got = d.join(format!("got-{name}"));
        let (rc, _o, err) = i8080(&[
            "disk",
            "get",
            hd.to_str().unwrap(),
            name,
            "-o",
            got.to_str().unwrap(),
        ]);
        assert_eq!(rc, 0, "disk get {name} failed: {err}");
        assert_eq!(
            std::fs::read(&got).unwrap(),
            pattern(*len),
            "{name} did not round-trip byte-identically"
        );

        // Independent structure check (the test's own reader, OS3BDOS's
        // entry layout): extents 0..n-1 in directory order, record counts
        // and the last extent's ubytes pin, word maps inside the data area,
        // and the file's bytes sit at the mapped blocks (block b at 2048*b).
        let (n, e) = name.split_once('.').unwrap();
        let (nb, eb) = (
            name8(&n.to_ascii_uppercase()),
            ext3(&e.to_ascii_uppercase()),
        );
        let ents: Vec<(u8, u8, u8, [u8; 16])> = (0..1024)
            .filter(|i| {
                img[i * 32] != 0xE5
                    && img[i * 32 + 1..i * 32 + 9] == nb
                    && img[i * 32 + 9..i * 32 + 12] == eb
            })
            .map(|i| {
                (
                    img[i * 32 + 12],
                    img[i * 32 + 13],
                    img[i * 32 + 15],
                    img[i * 32 + 16..i * 32 + 32].try_into().unwrap(),
                )
            })
            .collect();
        let blocks = len.div_ceil(2048);
        let extents = blocks.div_ceil(8);
        assert_eq!(
            ents.len(),
            extents,
            "{name} is not {extents} extent entries"
        );
        let mut done = 0usize;
        for (e, (ex, ub, rc, map)) in ents.iter().enumerate() {
            assert_eq!(*ex, e as u8, "{name} extent {e} has extent number {ex}");
            let n = blocks.min(done + 8) - done; // blocks in this extent
            let len_e = (len - done * 2048).min(8 * 2048);
            assert_eq!(
                *rc as usize,
                len_e.div_ceil(128),
                "{name} extent {e} record count wrong"
            );
            if e + 1 == extents {
                let want = if len.is_multiple_of(128) {
                    0x80
                } else {
                    (len & 0x7f) as u8
                };
                assert_eq!(*ub, want, "{name} last extent ubytes do not pin the tail");
            }
            for j in 0..n {
                let w = u16::from_le_bytes([map[2 * j], map[2 * j + 1]]);
                assert!(
                    (16..2040).contains(&(w as usize)),
                    "{name} block {j} out of data area"
                );
                let start = done * 2048 + j * 2048;
                let slice = &pattern(*len)[start..start + 2048.min(len - start)];
                assert_eq!(
                    &img[2048 * w as usize..][..slice.len()],
                    slice,
                    "{name} extent {e} block {j} does not hold the file bytes"
                );
            }
            done += n;
        }
    }
}
