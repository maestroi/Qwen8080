//! M3: `i8080 mkdisk <img>` — build and write a bootable 256,256-byte
//! 8" IBM 3740 image: the CP/M 2.2 system (DRI OS2CCP/OS3BDOS + this
//! project's BIOS, assembled from `cpm/`) on its two system tracks and
//! the nine Digital Research tools as files.
//!
//! Layout, grounded in the DRI sources (cpm2-plm.zip) and the real
//! 22srcimg disks:
//!
//! - 77 tracks x 26 sectors x 128 bytes; sector l of track t sits at
//!   physical TRANS[l] (the 8" skew, GOAL.md / CBIOS.ASM).
//! - System: CBIOS wboot loads 44 sectors from track 0, logical sector
//!   1, up into E400h — CCP (E400h, 0x800 slot) then BDOS (EC00h, 0xE00
//!   slot, its `bios equ` landing the BIOS at FA00h) — and the BIOS
//!   (FA00h, 6 sectors) follows on track 1. Track 0 logical 0 is the
//!   cold-start IPL area (the emulator boots the tracks directly; GOAL.md)
//!   and track 1 logical 25 is spare: both zero.
//! - Directory: track 2 (the DPB's "offset" 2), 64 entries of 32 bytes,
//!   stored skewed like all data (22srcimg carries record 1 at physical
//!   sector TRANS[1], not at the linear offset). Entry (OS3BDOS.ASM's
//!   constants + the real 22srcimg disks): disk/user byte 00h at 0, name
//!   1-8, type 9-11, extent 12, ubytes 13, modnum 14, record count 15,
//!   16-block map from block 2 (the directory owns blocks 0-1).
//! - Data: block b holds arecords 8b..8b+7; arecord r lives at track
//!   2+r/26, logical r%26 — BDOS's own mapping.

use i8080_asm::assemble;
use std::path::Path;

/// 77 tracks x 26 sectors x 128 bytes (GOAL.md).
pub const IMAGE_SIZE: usize = 256_256;

const SPT: usize = 26;
const SECS: usize = 128;

/// The 8" skew table: logical sector l (0-based) sits at physical
/// TRANS[l] (1-based), GOAL.md / CBIOS.ASM / DISKDEF.LIB.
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

/// Offset of logical sector `l` on track `t` (skew applied).
fn phys(track: usize, logical: usize) -> usize {
    (track * SPT + TRANS[logical] as usize - 1) * SECS
}

/// Offset of data-area arecord `r` (arecord 0 = track 2 logical 0).
fn data_off(arecord: usize) -> usize {
    phys(2 + arecord / SPT, arecord % SPT)
}

fn sys_src(name: &str) -> &'static str {
    match name {
        "OS2CCP.ASM" => include_str!("../../cpm/OS2CCP.ASM"),
        "OS3BDOS.ASM" => include_str!("../../cpm/OS3BDOS.ASM"),
        "BIOS.ASM" => include_str!("../../cpm/BIOS.ASM"),
        _ => panic!("unknown system source {name}"),
    }
}

/// Assemble one system module at `org`, zero-padded to its disk slot.
fn slot(name: &str, org: u16, size: usize) -> Vec<u8> {
    let bytes = assemble(sys_src(name), org)
        .unwrap_or_else(|e| panic!("{}: line {}: {}", name, e.line, e.msg));
    assert!(
        bytes.len() <= size,
        "{name} is {} bytes, slot is {size}",
        bytes.len()
    );
    let mut out = bytes;
    out.resize(size, 0);
    out
}

fn tool_bytes(name: &str) -> &'static [u8] {
    match name {
        "PIP" => include_bytes!("../../cpm/tools/PIP.COM"),
        "ED" => include_bytes!("../../cpm/tools/ED.COM"),
        "ASM" => include_bytes!("../../cpm/tools/ASM.COM"),
        "LOAD" => include_bytes!("../../cpm/tools/LOAD.COM"),
        "STAT" => include_bytes!("../../cpm/tools/STAT.COM"),
        "DDT" => include_bytes!("../../cpm/tools/DDT.COM"),
        "DUMP" => include_bytes!("../../cpm/tools/DUMP.COM"),
        "SUBMIT" => include_bytes!("../../cpm/tools/SUBMIT.COM"),
        "XSUB" => include_bytes!("../../cpm/tools/XSUB.COM"),
        _ => panic!("unknown tool {name}"),
    }
}

/// The system tracks, in CBIOS wboot's load order: 50 sectors = CCP
/// (0x800) + BDOS (0xE00) + BIOS (6 sectors), each padded to its slot.
fn system_bytes() -> Vec<u8> {
    let mut sys = slot("OS2CCP.ASM", 0xE400, 0x800);
    sys.extend(slot("OS3BDOS.ASM", 0xEC00, 0xE00));
    sys.extend(slot("BIOS.ASM", 0xFA00, 6 * SECS));
    sys
}

/// Build the whole image in memory.
pub fn build_image() -> Vec<u8> {
    let mut img = vec![0u8; IMAGE_SIZE];

    // System tracks: stream sector s (1-based) at track 0 logical s for
    // s <= 25, then track 1 logical s-26. Track 0 logical 0 (the IPL
    // area) and track 1 logical 25 stay zero.
    let sys = system_bytes();
    assert_eq!(sys.len(), 50 * SECS);
    for (s, chunk) in sys.chunks(SECS).enumerate() {
        let (track, logical) = if s < 25 { (0, s + 1) } else { (1, s - 25) };
        let off = phys(track, logical);
        img[off..off + SECS].copy_from_slice(chunk);
    }

    // Directory: nine tool entries, then the empty marker 0E5h.
    let mut block = 2usize;
    for (i, (name, ext)) in TOOLS.iter().enumerate() {
        let data = tool_bytes(name);
        let blocks = data.len().div_ceil(1024);
        let o = phys(2, i / 4) + (i % 4) * 32;
        // Entry layout per OS3BDOS.ASM's constants and the real 22srcimg
        // disks: byte 0 = disk/user byte (BDOS's search compares it with
        // the FCB's disk byte, so it must be 00h), 1-8 name, 9-11 type,
        // 12 extent, 13 ubytes, 14 modnum, 15 record count, 16-31 map.
        // Byte 13 = 0x80 pins the exact length (the tools are whole
        // 128-byte records): four of them (ED/LOAD/STAT/SUBMIT.COM) end in
        // a real 1Ah byte, which `disk get` must not strip as record
        // padding — only unpinned (byte 13 = 0, guest-written) entries
        // get their trailing 1Ah run stripped. BDOS's search skips byte 13.
        img[o] = 0;
        img[o + 1..o + 9].fill(b' ');
        img[o + 1..o + 1 + name.len()].copy_from_slice(name.as_bytes());
        img[o + 9..o + 12].copy_from_slice(ext.as_bytes());
        img[o + 12..o + 16].copy_from_slice(&[0, 0x80, 0, data.len().div_ceil(SECS) as u8]);
        for (j, b) in img[o + 16..o + 32].iter_mut().enumerate() {
            *b = if j < blocks { (block + j) as u8 } else { 0 };
        }
        block += blocks;
    }
    assert!(block <= 243, "tools do not fit the disk"); // DSM=242 blocks +1
    for i in TOOLS.len()..64 {
        let o = phys(2, i / 4) + (i % 4) * 32;
        img[o..o + 32].fill(0xE5);
    }

    // Tool data at the mapped blocks: block b -> arecords 8b..8b+7.
    let mut block = 2usize;
    for (name, _) in TOOLS.iter() {
        let data = tool_bytes(name);
        for (j, &b) in data.iter().enumerate() {
            let off = data_off(block * 8 + j / SECS) + j % SECS;
            img[off] = b;
        }
        block += data.len().div_ceil(1024);
    }

    img
}

/// Write the image to `path`, refusing to overwrite without `force`.
pub fn mkdisk_file(path: &Path, force: bool) -> Result<(), String> {
    if path.exists() && !force {
        return Err(format!(
            "i8080: mkdisk: {}: image exists (use --force to replace)",
            path.display()
        ));
    }
    std::fs::write(path, build_image())
        .map_err(|e| format!("i8080: mkdisk: {}: {e}", path.display()))
}
