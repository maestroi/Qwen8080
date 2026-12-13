//! M5: `i8080 disk put <img> <file>...` — store host files in a CP/M 2.2
//! image so they run from the A> prompt (ACCEPTANCE.md M5); M6 adds
//! `disk get <img> <file> [-o out]`, the inverse (the M6 gate pulls the
//! produced DUMP.COM off the image with it), and M8 `disk ls <img>`, the
//! image's directory listing without booting. The layout is
//! the one mkdisk.rs writes and every reference agrees on (DRI OS3BDOS
//! entry constants, the real 22srcimg disks, checks/cpm03_image.py): the
//! directory lives at track 2 stored skewed like all data, entry i at
//! logical sector i//4 byte (i%4)*32 — byte 0 the disk/user byte 00h (BDOS's
//! search compares it with the FCB), name 1-8, type 9-11, extent 12, reccnt
//! 15 = ceil(len/128), the 16-block map from block 2 (the directory owns
//! blocks 0-1), empty marker 0E5h; data block b holds arecords 8b..8b+7,
//! arecord r at track 2+r/26 logical r%26 (the 8" skew).

use std::path::Path;

use crate::mkdisk::IMAGE_SIZE;

const SPT: usize = 26;
const SECS: usize = 128;
/// The 8" skew table: logical sector l (0-based) sits at physical
/// TRANS[l] (1-based), GOAL.md / CBIOS.ASM / DISKDEF.LIB.
const TRANS: [u8; 26] = [
    1, 7, 13, 19, 25, 5, 11, 17, 23, 3, 9, 15, 21, 2, 8, 14, 20, 26, 6, 12, 18, 24, 4, 10, 16, 22,
];
/// The data area's block count (mkdisk's bound: DSM=242 blocks +1).
const DATA_BLOCKS: usize = 243;
/// One extent holds 128 records of 128 bytes; the entry's extent byte stays
/// 0, so a file larger than that is refused (multi-extent files are not
/// part of M5).
const MAX_ONE_EXTENT: usize = 128 * SECS;

/// Offset of logical sector `l` (0-based) on track `t` (skew applied).
fn phys(track: usize, logical: usize) -> usize {
    (track * SPT + TRANS[logical] as usize - 1) * SECS
}

/// Offset of data-area arecord `r` (arecord 0 = track 2 logical 0).
fn data_off(arecord: usize) -> usize {
    phys(2 + arecord / SPT, arecord % SPT)
}

/// Offset of directory entry `i` (0..64).
fn entry_off(i: usize) -> usize {
    phys(2, i / 4) + (i % 4) * 32
}

/// Split a host file name into the CP/M name (space-padded to 8) and type
/// (space-padded to 3), uppercased — the way CP/M itself reads `NAME.EXT`.
fn name_type(op: &str, path: &Path) -> Result<([u8; 8], [u8; 3]), String> {
    let file = path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| format!("i8080: {op}: {}: not a file name", path.display()))?;
    let (name, ext) = match file.split_once('.') {
        Some((n, e)) => (n, e),
        None => (file, ""),
    };
    if name.is_empty() {
        return Err(format!("i8080: {op}: {}: empty file name", path.display()));
    }
    // zip stops at the shorter side: pad short names, truncate long ones.
    let mut nm = [b' '; 8];
    for (o, b) in nm.iter_mut().zip(name.bytes()) {
        *o = b.to_ascii_uppercase();
    }
    let mut tp = [b' '; 3];
    for (o, b) in tp.iter_mut().zip(ext.bytes()) {
        *o = b.to_ascii_uppercase();
    }
    Ok((nm, tp))
}

/// Store every `files` entry in the image `image` (read in full, written
/// back once). A name already in the directory is replaced (its old blocks
/// freed); otherwise the first 0E5h-empty entry is used. Every failure is a
/// single-line Err; the image is never touched on failure.
pub fn put_files(image: &Path, files: &[&Path]) -> Result<(), String> {
    let mut img =
        std::fs::read(image).map_err(|e| format!("i8080: disk put: {}: {e}", image.display()))?;
    if img.len() != IMAGE_SIZE {
        return Err(format!(
            "i8080: disk put: {}: {} bytes — not a {}-byte CP/M image (see i8080 mkdisk)",
            image.display(),
            img.len(),
            IMAGE_SIZE
        ));
    }
    // Blocks the directory already references stay allocated.
    let mut used = [false; DATA_BLOCKS];
    for i in 0..64 {
        let o = entry_off(i);
        if img[o] != 0xE5 {
            for b in &img[o + 16..o + 32] {
                if *b != 0 {
                    used[*b as usize] = true;
                }
            }
        }
    }
    for f in files {
        let data =
            std::fs::read(f).map_err(|e| format!("i8080: disk put: {}: {e}", f.display()))?;
        let (name, ext) = name_type("disk put", f)?;
        if data.len() > MAX_ONE_EXTENT {
            return Err(format!(
                "i8080: disk put: {}: {} bytes — more than one extent ({}), not supported",
                f.display(),
                data.len(),
                MAX_ONE_EXTENT
            ));
        }
        let rc = data.len().div_ceil(SECS);
        let blocks = data.len().div_ceil(1024);
        // Replace an existing entry of the same name+type, or take an empty one.
        let slot = (0..64).find(|i| {
            let o = entry_off(*i);
            img[o] != 0xE5 && img[o + 1..o + 9] == name[..] && img[o + 9..o + 12] == ext[..]
        });
        let i = match slot {
            Some(i) => {
                let o = entry_off(i);
                for b in &img[o + 16..o + 32] {
                    if *b != 0 {
                        used[*b as usize] = false;
                    }
                }
                i
            }
            None => (0..64)
                .find(|i| img[entry_off(*i)] == 0xE5)
                .ok_or_else(|| "i8080: disk put: directory is full".to_string())?,
        };
        if used.iter().filter(|b| **b).count() + blocks > DATA_BLOCKS {
            return Err(format!(
                "i8080: disk put: {}: {} bytes — does not fit the disk",
                f.display(),
                data.len()
            ));
        }
        // Allocate the lowest free blocks (2 and up).
        let mut map = [0u8; 16];
        for m in map.iter_mut().take(blocks) {
            let b = used
                .iter()
                .skip(2)
                .position(|free| !*free)
                .map(|p| p + 2)
                .ok_or_else(|| "i8080: disk put: no free blocks".to_string())?;
            *m = b as u8;
            used[b] = true;
        }
        // The entry, then the data at the mapped blocks.
        let o = entry_off(i);
        img[o] = 0;
        img[o + 1..o + 9].copy_from_slice(&name);
        img[o + 9..o + 12].copy_from_slice(&ext);
        img[o + 12..o + 16].copy_from_slice(&[0, 0, 0, rc as u8]);
        // The file's length mod 128 in the entry's byte 13 (the ubytes field
        // BDOS's search skips): together with the record count it pins the
        // exact length — r == 0x80 means len = rc*128 (a whole number of
        // records), r == 0 means the entry is NOT pinned (guest-written, see
        // get), else len = (rc-1)*128+r — so get gives the file back
        // byte-exact instead of padded, and the 1Ah strip for unpinned
        // entries cannot eat the tail of a 128-multiple ending in 1Ah. Bytes
        // 14-15 stay real CP/M's (modnum 0, reccnt): BDOS's search compares
        // byte 14 against the FCB's, so it must stay 0.
        img[o + 13] = if data.len().is_multiple_of(SECS) {
            0x80
        } else {
            (data.len() & 0x7F) as u8
        };
        img[o + 16..o + 32].copy_from_slice(&map);
        for (j, &b) in data.iter().enumerate() {
            // Block map[j/1024] holds the (j%1024)-th byte's record:
            // arecord = block*8 + (j%1024)/128 (blocks need not be adjacent).
            img[data_off(map[j / 1024] as usize * 8 + (j % 1024) / SECS) + j % SECS] = b;
        }
    }
    std::fs::write(image, img).map_err(|e| format!("i8080: disk put: {}: {e}", image.display()))
}

/// M8: list the files of the image `image` — every non-0E5h directory
/// entry as `NAME.TYPE` (the type dropped when empty), one per line in
/// directory order. Multi-extent files (the real 22srcimg disks carry
/// them: OS3BDOS.ASM five entries, PIP.PLM four) list once, the way
/// CP/M's DIR shows a file, not its directory records. Every failure is a
/// single-line Err; the image is never modified.
pub fn list_files(image: &Path) -> Result<Vec<String>, String> {
    let img =
        std::fs::read(image).map_err(|e| format!("i8080: disk ls: {}: {e}", image.display()))?;
    if img.len() != IMAGE_SIZE {
        return Err(format!(
            "i8080: disk ls: {}: {} bytes — not a {}-byte CP/M image (see i8080 mkdisk)",
            image.display(),
            img.len(),
            IMAGE_SIZE
        ));
    }
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for i in 0..64 {
        let o = entry_off(i);
        if img[o] == 0xE5 {
            continue;
        }
        let name = String::from_utf8_lossy(&img[o + 1..o + 9]);
        let ext = String::from_utf8_lossy(&img[o + 9..o + 12]);
        let name = name.trim_end();
        let ext = ext.trim_end();
        if name.is_empty() {
            continue; // no name, no file (a directory record with nothing in it)
        }
        let fname = if ext.is_empty() {
            name.to_string()
        } else {
            format!("{name}.{ext}")
        };
        if seen.insert(fname.clone()) {
            out.push(fname);
        }
    }
    Ok(out)
}

/// M6: extract the file `file` (`NAME[.TYPE]`, matched case-insensitively
/// against the directory) from the image `image` back to the host. Without
/// `out` the normalized `NAME.TYPE` is written in the current directory.
/// The entry's record count and block map read the records back through the
/// same skew put_files wrote them with; the output is the file's exact bytes
/// when the entry pins the length (byte 13: 0x80 = whole records, 1..=127 =
/// tail length — put_files/mkdisk), else record-aligned rc*128 with the
/// trailing 1Ah run stripped (a guest-written entry — ED pads the last
/// record with <ENDFILE> — gets the typed text back, GOAL 6). Every
/// failure is a single-line Err; the image is never modified.
pub fn get_file(image: &Path, file: &Path, out: Option<&Path>) -> Result<(), String> {
    let img =
        std::fs::read(image).map_err(|e| format!("i8080: disk get: {}: {e}", image.display()))?;
    if img.len() != IMAGE_SIZE {
        return Err(format!(
            "i8080: disk get: {}: {} bytes — not a {}-byte CP/M image (see i8080 mkdisk)",
            image.display(),
            img.len(),
            IMAGE_SIZE
        ));
    }
    let (name, ext) = name_type("disk get", file)?;
    let i = (0..64)
        .find(|i| {
            let o = entry_off(*i);
            img[o] != 0xE5 && img[o + 1..o + 9] == name[..] && img[o + 9..o + 12] == ext[..]
        })
        .ok_or_else(|| format!("i8080: disk get: {}: not in the image", file.display()))?;
    let o = entry_off(i);
    let rc = img[o + 15] as usize;
    let map = &img[o + 16..o + 32];
    // Byte 13 pins the exact length (put_files/mkdisk): r == 0x80 → len =
    // rc*128, 1..=127 → len = (rc-1)*128+r. r == 0 means the entry was NOT
    // pinned by this tool — a guest-written file (ED's BDOS close leaves the
    // ubytes field zeroed, ED.PLM's DFUB count never reaches the directory) —
    // so the data is record-aligned rc*128 and its trailing 1Ah run is ED's
    // <ENDFILE> record padding (ED.PLM FINIS): get gives the typed text back,
    // not the padding (GOAL 6's ED-then-get workflow diffs against the host
    // copy). A real-CP/M entry whose last record legitimately ends in 1Ah
    // loses that tail — the unpinned contract's one trade.
    let r = img[o + 13] as usize;
    let total = if rc == 0 {
        0
    } else if r == 0 || r == 0x80 {
        rc * SECS
    } else {
        (rc - 1) * SECS + r
    };
    let mut data = vec![0u8; total];
    for (j, byte) in data.iter_mut().enumerate() {
        // Same arecord formula as put_files: block map[j/1024] holds the
        // (j%1024)-th byte's record, at track 2+r/26 logical r%26.
        let off = data_off(map[j / (8 * SECS)] as usize * 8 + (j % (8 * SECS)) / SECS) + j % SECS;
        *byte = img[off];
    }
    if r == 0 && rc != 0 {
        let end = data.iter().rposition(|&b| b != 0x1A).map_or(0, |p| p + 1);
        data.truncate(end);
    }
    let default = {
        let n = std::str::from_utf8(&name).unwrap().trim_end().to_string();
        let e = std::str::from_utf8(&ext).unwrap().trim_end();
        if e.is_empty() {
            n
        } else {
            format!("{n}.{e}")
        }
    };
    let out = out
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| std::path::PathBuf::from(&default));
    std::fs::write(&out, data).map_err(|e| format!("i8080: disk get: {}: {e}", out.display()))
}
