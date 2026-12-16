//! M5: `i8080 disk put <img> <file>...` — store host files in a CP/M 2.2
//! image so they run from the A> prompt (ACCEPTANCE.md M5); M6 adds
//! `disk get <img> <file> [-o out]`, the inverse (the M6 gate pulls the
//! produced DUMP.COM off the image with it), and M8 `disk ls <img>`, the
//! image's directory listing without booting. M4a makes every disk command
//! work on BOTH image kinds: the kind is known from the file size (GOAL —
//! "the kind is known from the file size, and an image of any other size
//! gives a one-line error"), so [`Kind::of`] dispatches the geometry below
//! and any other size is a one-line Err.
//!
//! The 8" layout is the one mkdisk.rs writes and every reference agrees on
//! (DRI OS3BDOS entry constants, the real 22srcimg disks,
//! checks/cpm03_image.py): the directory lives at track 2 stored skewed like
//! all data, entry i at logical sector i//4 byte (i%4)*32 — byte 0 the
//! disk/user byte 00h (BDOS's search compares it with the FCB), name 1-8,
//! type 9-11, extent 12, reccnt 15 = ceil(len/128), the 16-block map from
//! block 2 (the directory owns blocks 0-1), empty marker 0E5h; data block b
//! holds arecords 8b..8b+7, arecord r at track 2+r/26 logical r%26 (the 8"
//! skew). The z80pack-hd layout (GOAL.md's facts, cpmtools' `z80pack-hd`
//! diskdef): 2K blocks, no system tracks and no skew — the directory at
//! block 0 (1024 entries, entry i at byte 32*i, DRM 1023), data from block
//! 16 with block b at byte 2048*b (DSM 2039), same entry layout — but the
//! map is eight little-endian word entries per extent (double mode: maxall
//! 2039 >= 256 clears BDOS's `single`), and a file larger than one extent
//! (8 blocks = 16K) spans consecutive extent entries (M5a — the HI-TECH C
//! dist's LIBC.LIB is 85,376 bytes).

use std::path::Path;

const SECS: usize = 128;
/// The 8" skew table: logical sector l (0-based) sits at physical
/// TRANS[l] (1-based), GOAL.md / CBIOS.ASM / DISKDEF.LIB.
const TRANS: [u8; 26] = [
    1, 7, 13, 19, 25, 5, 11, 17, 23, 3, 9, 15, 21, 2, 8, 14, 20, 26, 6, 12, 18, 24, 4, 10, 16, 22,
];
const SPT8: usize = 26;

/// The image kinds a disk command understands — known from the file size
/// (GOAL). M4a: the 8" IBM 3740 image and the z80pack-hd 4 MB image.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// `mkdisk`'s 8" image: 256,256 bytes, 1K blocks, skewed, 64 entries.
    Floppy8,
    /// `mkdisk --hd`'s z80pack-hd image: 4,177,920 bytes, 2K blocks,
    /// linear, 1024 entries, no system tracks.
    Hd4mb,
}

impl Kind {
    /// The kind of an image of `len` bytes — None for any other size.
    pub fn of(len: usize) -> Option<Kind> {
        match len {
            crate::mkdisk::IMAGE_SIZE => Some(Kind::Floppy8),
            crate::mkdisk::HD_IMAGE_SIZE => Some(Kind::Hd4mb),
            _ => None,
        }
    }

    /// The one-line error every disk command shares for an image that is
    /// not one of the two kinds.
    pub fn size_error(op: &str, path: &std::path::Path, len: usize) -> String {
        format!(
            "i8080: {op}: {}: {} bytes — not a CP/M image ({}- or {}-byte; see i8080 mkdisk)",
            path.display(),
            len,
            crate::mkdisk::IMAGE_SIZE,
            crate::mkdisk::HD_IMAGE_SIZE
        )
    }

    /// Bytes per block (BLM+1 sectors: 8 or 16).
    fn block_size(self) -> usize {
        match self {
            Kind::Floppy8 => 1024,
            Kind::Hd4mb => 2048,
        }
    }

    /// Directory entries (DRM+1).
    fn dir_entries(self) -> usize {
        match self {
            Kind::Floppy8 => 64,
            Kind::Hd4mb => 1024,
        }
    }

    /// The first allocatable data block (the directory owns 0..this).
    fn first_data_block(self) -> usize {
        match self {
            Kind::Floppy8 => 2,
            Kind::Hd4mb => 16,
        }
    }

    /// The highest block number (DSM) — the allocation bound.
    fn max_block(self) -> usize {
        match self {
            Kind::Floppy8 => 242, // mkdisk's bound: DSM=242 blocks +1
            Kind::Hd4mb => 2039,  // GOAL: 2040 blocks, DSM 2039
        }
    }

    /// Blocks one extent covers. The 8" map is sixteen single-byte entries
    /// (single mode — maxall 242 < 256, so selectdisk keeps `single`); the
    /// hard disk's map is eight little-endian word entries (double mode —
    /// maxall 2039 >= 256 clears `single`, and getdm reads the word at
    /// dm+2*position), so one extent is eight 2K blocks. Both are 16K per
    /// extent; a larger file spans consecutive extent entries (M5a — the
    /// HI-TECH C dist's LIBC.LIB is 85,376 bytes).
    fn blocks_per_extent(self) -> usize {
        match self {
            Kind::Floppy8 => 16,
            Kind::Hd4mb => 8,
        }
    }
}

/// The block numbers a directory entry's 16-byte map field holds, in the
/// kind's mode: sixteen single bytes on the 8", eight little-endian words
/// on the hard disk (BDOS's getdm).
fn map_blocks(kind: Kind, map: &[u8; 16]) -> Vec<u16> {
    match kind {
        Kind::Floppy8 => map.iter().map(|&b| u16::from(b)).collect(),
        Kind::Hd4mb => (0..8)
            .map(|j| u16::from_le_bytes([map[2 * j], map[2 * j + 1]]))
            .collect(),
    }
}

/// Write an extent's block numbers into its 16-byte map field, in the
/// kind's mode.
fn set_map_blocks(kind: Kind, map: &mut [u8; 16], blocks: &[u16]) {
    match kind {
        Kind::Floppy8 => {
            for (m, &b) in map.iter_mut().zip(blocks) {
                *m = b as u8;
            }
        }
        Kind::Hd4mb => {
            for (j, &b) in blocks.iter().enumerate() {
                map[2 * j..2 * j + 2].copy_from_slice(&b.to_le_bytes());
            }
        }
    }
}

/// Offset of logical sector `l` (0-based) on track `t` of the 8" image
/// (skew applied).
fn phys8(track: usize, logical: usize) -> usize {
    (track * SPT8 + TRANS[logical] as usize - 1) * SECS
}

/// Offset of directory entry `i` of the image `kind`.
fn entry_off(kind: Kind, i: usize) -> usize {
    match kind {
        // The 8" directory lives at track 2, stored skewed like all data.
        Kind::Floppy8 => phys8(2, i / 4) + (i % 4) * 32,
        // The hard disk: skew 0, directory at block 0 — entry i at 32*i.
        Kind::Hd4mb => i * 32,
    }
}

/// Offset of data-area arecord `r` (arecord 0 = the first data record:
/// track 2 logical 0 on the 8", block 16 byte 0 on the hard disk).
fn data_off(kind: Kind, arecord: usize) -> usize {
    match kind {
        Kind::Floppy8 => phys8(2 + arecord / SPT8, arecord % SPT8),
        Kind::Hd4mb => crate::mkdisk::HD_DIR_BLOCK_BYTES + arecord * SECS,
    }
}

/// Offset of byte `j` of a file extent whose block numbers are `blocks`:
/// block `j/block_size` holds the block, the byte sits at record
/// `(j%block_size)/128` of it. The two kinds count arecords differently
/// (data_off): on the 8" an arecord is an absolute sector index from track
/// 2 — the directory's 16 sectors (blocks 0-1) come first, so the block
/// number times the sectors-per-block lands right after them; on the hard
/// disk an arecord is relative to the data area (arecord 0 = block 16,
/// byte 32768), so the directory's 16 blocks come off the block number
/// first.
fn file_byte_off(kind: Kind, blocks: &[u16], j: usize) -> usize {
    let blk = blocks[j / kind.block_size()] as usize;
    let rec = (j % kind.block_size()) / SECS;
    let base = match kind {
        Kind::Floppy8 => blk,
        Kind::Hd4mb => blk - kind.first_data_block(),
    };
    data_off(kind, base * (kind.block_size() / SECS) + rec) + j % SECS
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

/// Read the image `image` in full and dispatch its kind by size (GOAL: the
/// kind is known from the file size); any other size is a one-line Err.
fn read_image(op: &str, image: &Path) -> Result<(Kind, Vec<u8>), String> {
    let img = std::fs::read(image).map_err(|e| format!("i8080: {op}: {}: {e}", image.display()))?;
    let kind = Kind::of(img.len()).ok_or_else(|| Kind::size_error(op, image, img.len()))?;
    Ok((kind, img))
}

/// Store every `files` entry in the image `image` (read in full, written
/// back once). A name already in the directory is replaced (every extent
/// entry of the old file is freed and cleared); otherwise the first
/// 0E5h-empty entry is used. A file larger than one extent (16K) spans
/// consecutive extent entries with extent numbers — the layout BDOS's
/// open$reel walks and the hard disk's double-mode map demands (M5a: the
/// compiler's LIBC.LIB is 85,376 bytes). Every failure is a single-line
/// Err; the image is never touched on failure.
pub fn put_files(image: &Path, files: &[&Path]) -> Result<(), String> {
    let (kind, mut img) = read_image("disk put", image)?;
    let dir_entries = kind.dir_entries();
    // Blocks the directory already references stay allocated.
    let mut used = vec![false; kind.max_block() + 1];
    for i in 0..dir_entries {
        let o = entry_off(kind, i);
        if img[o] != 0xE5 {
            for b in map_blocks(kind, img[o + 16..o + 32].try_into().unwrap()) {
                if b != 0 && (b as usize) < used.len() {
                    used[b as usize] = true;
                }
            }
        }
    }
    for f in files {
        let data =
            std::fs::read(f).map_err(|e| format!("i8080: disk put: {}: {e}", f.display()))?;
        let (name, ext) = name_type("disk put", f)?;
        let blocks = data.len().div_ceil(kind.block_size());
        let bpe = kind.blocks_per_extent();
        let extents = blocks.div_ceil(bpe);
        if extents > 32 {
            return Err(format!(
                "i8080: disk put: {}: {} bytes — more than 32 extents, not supported",
                f.display(),
                data.len()
            ));
        }
        // Replace an existing file of the same name+type: free and clear
        // every one of its extent entries, write the new ones from the
        // first slot so a file's extents stay consecutive.
        let mut slot: Option<usize> = None;
        for i in 0..dir_entries {
            let o = entry_off(kind, i);
            if img[o] != 0xE5 && img[o + 1..o + 9] == name[..] && img[o + 9..o + 12] == ext[..] {
                for b in map_blocks(kind, img[o + 16..o + 32].try_into().unwrap()) {
                    if b != 0 && (b as usize) < used.len() {
                        used[b as usize] = false;
                    }
                }
                img[o..o + 32].fill(0xE5);
                if slot.is_none() {
                    slot = Some(i);
                }
            }
        }
        let first = match slot {
            Some(i) => i,
            None => (0..dir_entries)
                .find(|i| img[entry_off(kind, *i)] == 0xE5)
                .ok_or_else(|| "i8080: disk put: directory is full".to_string())?,
        };
        if first + extents > dir_entries {
            return Err(format!(
                "i8080: disk put: {}: {} bytes — directory is full",
                f.display(),
                data.len()
            ));
        }
        if used.iter().filter(|b| **b).count() + blocks > kind.max_block() + 1 {
            return Err(format!(
                "i8080: disk put: {}: {} bytes — does not fit the disk",
                f.display(),
                data.len()
            ));
        }
        // The extent entries, then the data at the mapped blocks.
        let mut done = 0usize; // blocks written so far
        for e in 0..extents {
            let o = entry_off(kind, first + e);
            let n = (blocks - done).min(bpe); // blocks in this extent
                                              // Allocate the lowest free blocks from the first data block up.
            let mut map = [0u8; 16];
            let mut here: Vec<u16> = Vec::with_capacity(n);
            for _ in 0..n {
                let b = used
                    .iter()
                    .skip(kind.first_data_block())
                    .position(|free| !*free)
                    .map(|p| p + kind.first_data_block())
                    .ok_or_else(|| "i8080: disk put: no free blocks".to_string())?;
                here.push(b as u16);
                used[b] = true;
            }
            set_map_blocks(kind, &mut map, &here);
            let start = done * kind.block_size();
            let len = (data.len() - start).min(bpe * kind.block_size());
            img[o] = 0;
            img[o + 1..o + 9].copy_from_slice(&name);
            img[o + 9..o + 12].copy_from_slice(&ext);
            img[o + 12] = e as u8; // the extent number
                                   // Byte 13 pins the file's exact length — only the LAST extent
                                   // entry carries it (0x80 = whole records, 1..=127 = the tail's
                                   // used bytes); the intermediate extents are whole records.
                                   // Together with the record counts it pins the length, so get
                                   // gives the file back byte-exact instead of padded, and the 1Ah
                                   // strip for unpinned entries cannot eat the tail of a
                                   // 128-multiple ending in 1Ah. Byte 14 stays 0 (the modnum BDOS's
                                   // search compares against the FCB's).
            img[o + 13] = if e + 1 == extents {
                if data.len().is_multiple_of(SECS) {
                    0x80
                } else {
                    (data.len() & 0x7F) as u8
                }
            } else {
                0x80
            };
            img[o + 14] = 0;
            img[o + 15] = len.div_ceil(SECS) as u8; // this extent's record count
            img[o + 16..o + 32].copy_from_slice(&map);
            for (j, &byte) in data[start..start + len].iter().enumerate() {
                img[file_byte_off(kind, &here, j)] = byte;
            }
            // The file's last record tail-fills with CP/M's EOF character:
            // guests read records back whole (the HI-TECH chain's CPP
            // rand-writes its preprocessed image and reads the record back),
            // and a 0x00 tail is what P1 rejects as "illegal character (00)"
            // — real CP/M text files end their last record with 0x1A (ED's
            // <ENDFILE> padding). The entry's byte-13 pin keeps `disk get`
            // byte-exact; a whole number of records has no partial record to
            // fill.
            if e + 1 == extents && len % SECS != 0 {
                for j in len..len + (SECS - len % SECS) {
                    img[file_byte_off(kind, &here, j)] = 0x1A;
                }
            }
            done += n;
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
    let (kind, img) = read_image("disk ls", image)?;
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for i in 0..kind.dir_entries() {
        let o = entry_off(kind, i);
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
/// A multi-extent file's extent entries are walked in extent-NUMBER order
/// (byte 12) — the order BDOS's open$reel/`search` reads them in, wherever
/// the entries sit in the directory (put_files writes them consecutive, a
/// guest's are scattered); the highest extent's record count and ubytes
/// field pin the exact length.
/// The entry's record count and block map read the records back through the
/// same mapping put_files wrote them with; the output is the file's exact
/// bytes when the entry pins the length (byte 13: 0x80 = whole records,
/// 1..=127 = tail length — put_files/mkdisk), else record-aligned rc*128
/// with the trailing 1Ah run stripped (a guest-written entry — ED pads the
/// last record with <ENDFILE> — gets the typed text back, GOAL 6). Every
/// failure is a single-line Err; the image is never modified.
pub fn get_file(image: &Path, file: &Path, out: Option<&Path>) -> Result<(), String> {
    let (kind, img) = read_image("disk get", image)?;
    let (name, ext) = name_type("disk get", file)?;
    let mut ents: Vec<usize> = (0..kind.dir_entries())
        .filter(|i| {
            let o = entry_off(kind, *i);
            img[o] != 0xE5 && img[o + 1..o + 9] == name[..] && img[o + 9..o + 12] == ext[..]
        })
        .collect();
    // BDOS reads a file's extents BY EXTENT NUMBER, not by directory
    // position: open$reel calls `search` for each next extent, and search
    // scans the whole directory from the start matching name+ext+extnum
    // (OS3BDOS.ASM) — and BDOS's `make` puts a new extent's entry in the
    // first empty slot, so a guest-written multi-extent file's extents are
    // scattered across the directory. Walk them in extent-number order
    // (byte 12; stable, so a corrupt duplicate keeps directory order).
    ents.sort_by_key(|&i| img[entry_off(kind, i) + 12]);
    let Some(&first) = ents.first() else {
        return Err(format!(
            "i8080: disk get: {}: not in the image",
            file.display()
        ));
    };
    let mut total_recs = 0usize;
    let mut last_o = entry_off(kind, first);
    for &i in &ents {
        let o = entry_off(kind, i);
        total_recs += img[o + 15] as usize;
        last_o = o;
    }
    // Byte 13 of the LAST extent entry pins the exact length (put_files/
    // mkdisk): r == 0x80 → len = recs*128, 1..=127 → len = (recs-1)*128+r.
    // r == 0 means the entry was NOT pinned by this tool — a guest-written
    // file (ED's BDOS close leaves the ubytes field zeroed, ED.PLM's DFUB
    // count never reaches the directory) — so the data is record-aligned
    // recs*128 and its trailing 1Ah run is ED's <ENDFILE> record padding
    // (ED.PLM FINIS): get gives the typed text back, not the padding
    // (GOAL 6's ED-then-get workflow diffs against the host copy). A
    // real-CP/M entry whose last record legitimately ends in 1Ah loses that
    // tail — the unpinned contract's one trade.
    let r = img[last_o + 13] as usize;
    let total = if total_recs == 0 {
        0
    } else if r == 0 || r == 0x80 {
        total_recs * SECS
    } else {
        (total_recs - 1) * SECS + r
    };
    let mut data = vec![0u8; total];
    // Same mapping as put_files, per extent: the entry's map holds the
    // extent's block numbers, byte j of the extent sits at record
    // (j%block_size)/128 of block j/block_size.
    let mut off = 0usize;
    for &i in &ents {
        let o = entry_off(kind, i);
        let rc = img[o + 15] as usize;
        let blocks = map_blocks(kind, img[o + 16..o + 32].try_into().unwrap());
        let n = (rc * SECS).min(data.len() - off);
        for j in 0..n {
            data[off + j] = img[file_byte_off(kind, &blocks, j)];
        }
        off += rc * SECS;
    }
    if r == 0 && total_recs != 0 {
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
