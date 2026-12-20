//! M3 ground truth: `i8080 mkdisk cpm.img` writes a bootable 256,256-byte
//! 8" IBM 3740 image — the CP/M system on its two system tracks and the
//! Digital Research tools as files — and never overwrites without --force.
//!
//! Every expected value comes from a reference, not from this program:
//! - GOAL.md: 256,256 bytes; 77 tracks x 26 sectors x 128; 2 reserved
//!   system tracks; skew 1,7,13,19,25,5,11,17,23,3,9,15,21,2,8,14,20,26,
//!   6,12,18,24,4,10,16,22; the tools PIP, ED, ASM, LOAD, STAT, DDT,
//!   DUMP, SUBMIT, XSUB.
//! - CBIOS.ASM / OS3BDOS.ASM (cpm2-plm): wboot loads 44 sectors (track 0
//!   sector 2 up) into E400h — CCP+BDOS; the BIOS (FA00h) follows on the
//!   system tracks (6 sectors, FA00h..FD00h); the directory sits at track
//!   2 ("track offset 2"), 64 entries of 32 bytes (dirmax 63, dskmap 16,
//!   empty = 0E5h — the erase marker the sanitized 22srcimg disks carry).
//! - The committed cpm/tools/*.COM: file sizes (rc = records of 128,
//!   blocks = 1024) and bytes — the image's file data must equal them.
//! - 22srcimg (real CP/M 2.2 disks): the first data block is 2 (the
//!   directory owns blocks 0-1), directory at track 2 sector 0.

use i8080_cli::mkdisk::{build_image, mkdisk_file};
use std::path::PathBuf;

const SPT: usize = 26;
const SECS: usize = 128;
/// The 8" skew table (1-based physical sectors), GOAL.md / CBIOS.ASM.
const TRANS: [u8; 26] = [
    1, 7, 13, 19, 25, 5, 11, 17, 23, 3, 9, 15, 21, 2, 8, 14, 20, 26, 6, 12, 18, 24, 4, 10, 16, 22,
];
/// The nine DRI tools, in GOAL.md's order.
const TOOLS: [(&str, &str); 9] = [
    ("PIP", "COM"),
    ("ED", "COM"),
    ("ASM", "COM"),
    ("LOAD", "COM"),
    ("STAT", "COM"),
    ("DDT", "COM"),
    ("DUMP", "COM"),
    ("SUBMIT", "COM"),
    ("XSUB", "COM"),
];

fn tool_bytes(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("cpm")
        .join("tools")
        .join(format!("{name}.COM"));
    std::fs::read(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

/// Image offset of logical sector `l` (0-based) on track `t`.
fn phys_off(t: usize, l: usize) -> usize {
    (t * SPT + TRANS[l] as usize - 1) * SECS
}

/// Image offset of data-area arecord `r` (sectors from track 2 onward).
fn data_off(r: usize) -> usize {
    let t = 2 + r / SPT;
    phys_off(t, r % SPT)
}

#[test]
fn image_is_the_documented_size() {
    assert_eq!(build_image().len(), 77 * SPT * SECS);
}

#[test]
fn boot_record_and_unused_system_sectors_are_zero() {
    let img = build_image();
    // The emulator's cold boot loads the system tracks directly (GOAL.md
    // "Booting"); the IPL sector and the one spare system sector are
    // zero, and no file data reaches the system tracks or the directory.
    for &off in img[phys_off(0, 0)..phys_off(0, 0) + SECS].iter() {
        assert_eq!(off, 0, "boot record is not zero");
    }
    let spare = phys_off(1, 25);
    assert!(img[spare..spare + SECS].iter().all(|&b| b == 0));
}

#[test]
fn system_tracks_hold_ccp_bdos_and_bios() {
    let img = build_image();
    // Stream sector s (s=1..44: CCP+BDOS at E400h+(s-1)*128; s=45..50:
    // BIOS at FA00h+(s-45)*128) lives on track 0 logical 1..25, then
    // track 1 logical 0..24 — CBIOS wboot's load order.
    let asm_src = |name: &str| {
        std::fs::read_to_string(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("..")
                .join("cpm")
                .join(name),
        )
        .unwrap()
    };
    // Each module occupies its memory slot on disk (CCP 0x800 at E400h,
    // BDOS 0xE00 at EC00h — GOAL.md's fixed addresses — BIOS 6 sectors
    // at FA00h), zero-padded where the module is shorter than its slot.
    let mut system: Vec<u8> = Vec::new();
    for (name, org, size) in [
        ("OS2CCP.ASM", 0xE400u16, 0x800usize),
        ("OS3BDOS.ASM", 0xEC00, 0xE00),
        ("BIOS.ASM", 0xFA00, 6 * SECS),
    ] {
        let mut b = i8080_asm::assemble(&asm_src(name), org).unwrap();
        assert!(b.len() <= size, "{name} overflows its slot");
        b.resize(size, 0);
        system.extend(b);
    }
    assert_eq!(
        system.len(),
        50 * SECS,
        "CCP+BDOS+BIOS must fill 50 sectors"
    );
    for (s, sector) in system.chunks(SECS).enumerate() {
        let track = if s < 25 { 0 } else { 1 };
        let logical = if s < 25 { s + 1 } else { s - 25 };
        let off = phys_off(track, logical);
        assert_eq!(
            &img[off..off + SECS],
            sector,
            "system sector {} (t{track} L{logical}) mismatch",
            s + 1
        );
    }
    // The BIOS on disk carries the documented tables: 17 jmp vectors at
    // FA00h, the skew table, and the 15-byte DPB (CBIOS/DISKDEF values).
    // The tables span skewed sectors, so read them per sector: the BIOS
    // occupies track 1 logical 19..24 (stream sectors 45..50).
    let bios_off = phys_off(1, 19);
    for i in 0..17 {
        assert_eq!(img[bios_off + i * 3], 0xC3, "BIOS vector {i} is not a jmp");
    }
    let s0 = phys_off(1, 19);
    let s1 = phys_off(1, 20);
    // vectors 0..51, dpbase 51..115, trans 115..141, dpblk 141..156
    let mut trans_img = Vec::new();
    trans_img.extend_from_slice(&img[s0 + 115..s0 + 128]);
    trans_img.extend_from_slice(&img[s1..s1 + 13]);
    assert_eq!(trans_img, &TRANS[..], "skew table in the image");
    assert_eq!(
        &img[s1 + 13..s1 + 28],
        &[26, 0, 3, 7, 0, 242, 0, 63, 0, 192, 0, 16, 0, 2, 0][..],
        "DPB in the image"
    );
}

#[test]
fn directory_lists_the_nine_tools() {
    let img = build_image();
    // The directory is stored skewed like all data: 22srcimg (a real CP/M
    // 2.2 disk) carries directory record 1 at physical sector TRANS[1]=7,
    // while the linear offset is erased (0E5h). Entry i lives in logical
    // sector i/4 of track 2, byte (i%4)*32.
    let entry_off = |i: usize| phys_off(2, i / 4) + (i % 4) * 32;
    let mut block = 2usize; // the directory owns blocks 0-1 (22srcimg)
    for (i, (name, ext)) in TOOLS.iter().enumerate() {
        let data = tool_bytes(name);
        let rc = data.len().div_ceil(SECS);
        let blocks = data.len().div_ceil(1024);
        let o = entry_off(i);
        let e = &img[o..o + 32];
        // OS3BDOS.ASM's constants + the real 22srcimg entries: byte 0 is
        // the disk/user byte BDOS's search compares with the FCB's (00h),
        // 12 extent, 13 ubytes, 14 modnum, 15 the record count.
        assert_eq!(e[0], 0, "{name}: disk/user byte");
        let mut want_name = [b' '; 8];
        want_name[..name.len()].copy_from_slice(name.as_bytes());
        assert_eq!(&e[1..9], &want_name[..], "{name}: name field");
        let mut want_ext = [b' '; 3];
        want_ext[..ext.len()].copy_from_slice(ext.as_bytes());
        assert_eq!(&e[9..12], &want_ext[..], "{name}: extension");
        assert_eq!(
            &e[12..16],
            &[0, 0x80, 0, rc as u8][..],
            "{name}: EX/ubytes/modnum/reccnt"
        );
        let mut want_map = [0u8; 16];
        for (j, b) in want_map.iter_mut().enumerate().take(blocks) {
            *b = (block + j) as u8;
        }
        assert_eq!(&e[16..32], &want_map[..], "{name}: disk map");
        block += blocks;
    }
    assert!(block <= 242, "tools do not fit the disk");
    // The rest of the directory is the documented empty marker.
    for i in TOOLS.len()..64 {
        let o = entry_off(i);
        assert!(
            img[o..o + 32].iter().all(|&b| b == 0xE5),
            "entry {i} is not the empty marker"
        );
    }
}

#[test]
fn tool_data_sits_at_the_mapped_blocks_with_skew() {
    let img = build_image();
    let mut block = 2usize;
    for (name, _) in TOOLS.iter() {
        let data = tool_bytes(name);
        for (j, b) in data.iter().enumerate() {
            let r = block * 8 + j / SECS; // arecord from the data area
            let off = data_off(r) + j % SECS;
            assert_eq!(img[off], *b, "{name} byte {j} not at mapped block {block}");
        }
        block += data.len().div_ceil(1024);
    }
    // Nothing else on the disk: everything outside system tracks,
    // directory and tool data is zero.
    let mut used = vec![false; img.len()];
    for t in 0..2 {
        for l in 0..SPT {
            let o = phys_off(t, l);
            used[o..o + SECS].fill(true);
        }
    }
    for l in 0..16 {
        let o = phys_off(2, l);
        used[o..o + SECS].fill(true);
    }
    block = 2;
    for (name, _) in TOOLS.iter() {
        let n = tool_bytes(name).len();
        for r in block * 8..block * 8 + n.div_ceil(SECS) {
            let o = data_off(r);
            used[o..o + SECS].fill(true);
        }
        block += n.div_ceil(1024);
    }
    // Everything outside system tracks, directory and tool data is zero.
    for (o, u) in used.iter().enumerate() {
        if !u {
            assert_eq!(img[o], 0, "unused sector at {o} is not zero");
        }
    }
}

#[test]
fn mkdisk_never_overwrites_without_force() {
    let dir = std::env::temp_dir().join(format!("opencode-cpm03-mkdisk-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let img = dir.join("cpm.img");
    let _ = std::fs::remove_file(&img);
    mkdisk_file(&img, false).unwrap();
    assert_eq!(std::fs::metadata(&img).unwrap().len(), 256256);
    let before = std::fs::read(&img).unwrap();
    let err = mkdisk_file(&img, false).unwrap_err();
    assert!(!err.is_empty(), "rerun gave no error");
    assert!(!err.contains('\n'), "error is not one line: {err}");
    assert!(!err.to_lowercase().contains("panic"));
    assert_eq!(std::fs::read(&img).unwrap(), before, "rerun overwrote");
    // --force replaces it with a fresh image.
    mkdisk_file(&img, true).unwrap();
    assert_eq!(std::fs::read(&img).unwrap(), build_image());
    let _ = std::fs::remove_file(&img);
    let _ = std::fs::remove_dir(&dir);
}

/// The CLI contract (one line, rc 1, image untouched) through the real
/// binary — the same paths checks/cpm03.sh runs.
#[test]
fn cli_mkdisk_matches_the_contract() {
    let dir = std::env::temp_dir().join(format!("opencode-cpm03-cli-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let img = dir.join("cpm.img");
    let _ = std::fs::remove_file(&img);
    let bin = env!("CARGO_BIN_EXE_i8080");
    let st = std::process::Command::new(bin)
        .args(["mkdisk", img.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        st.status.success(),
        "mkdisk failed: {}",
        String::from_utf8_lossy(&st.stderr)
    );
    let before = std::fs::read(&img).unwrap();
    let st = std::process::Command::new(bin)
        .args(["mkdisk", img.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(st.status.code(), Some(1));
    let err = String::from_utf8_lossy(&st.stderr);
    assert_eq!(err.lines().count(), 1, "rerun error is not one line: {err}");
    assert!(!err.to_lowercase().contains("panic"));
    assert_eq!(std::fs::read(&img).unwrap(), before, "rerun overwrote");
    let st = std::process::Command::new(bin)
        .args(["mkdisk", "--force", img.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        st.status.success(),
        "--force failed: {}",
        String::from_utf8_lossy(&st.stderr)
    );
    assert_eq!(std::fs::metadata(&img).unwrap().len(), 256256);
    let _ = std::fs::remove_file(&img);
    let _ = std::fs::remove_dir(&dir);
}
