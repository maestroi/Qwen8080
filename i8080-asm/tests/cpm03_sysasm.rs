//! M3 ground truth: the assembler reads the CP/M 2.2 system sources —
//! `set` directives and `ds word`/`ds byte` (OS3BDOS.ASM uses both), and
//! the three modules the system tracks are built from assemble at their
//! documented 64K addresses.
//!
//! Expected values are the documented ones, not this program's output:
//! - GOAL.md "Facts about the target": CCP at E400h, BDOS at EC00h (the
//!   module ends in F9xx so OS3BDOS's own `bios equ ($ and 0ff00h)+100h`
//!   lands the BIOS at FA00h), BIOS at FA00h.
//! - The 8" tables from CBIOS.ASM / DISKDEF.LIB (cpm2-plm.zip): skew
//!   1,7,13,...; DPB 26,3,7,0,242,63,192,16,2 (the 15-byte layout
//!   OS3BDOS.ASM reads: sectpt, blkshf, blkmsk, extmsk, maxall, dirmax,
//!   dirblk, chksiz, offset).
//! - The BIOS on disk gets 6 sectors (FA00h..FD00h): the rest of tracks
//!   0-1 is CCP+BDOS (44 sectors, CBIOS wboot's nsects) + the boot area.

use i8080_asm::assemble;
use std::path::PathBuf;

fn cpm_src(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("cpm")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

/// The 8" skew table, 1-based physical sectors (GOAL.md / CBIOS.ASM).
const TRANS: [u8; 26] = [
    1, 7, 13, 19, 25, 5, 11, 17, 23, 3, 9, 15, 21, 2, 8, 14, 20, 26, 6, 12, 18, 24, 4, 10, 16, 22,
];

/// The 8" disk parameter block as OS3BDOS.ASM reads it (15 bytes).
const DPBLK: [u8; 15] = [26, 0, 3, 7, 0, 242, 0, 63, 0, 192, 0, 16, 0, 2, 0];

fn ok(src: &str, org: u16) -> Vec<u8> {
    match assemble(src, org) {
        Ok(bytes) => bytes,
        Err(e) => panic!("assemble failed at line {}: {}", e.line, e.msg),
    }
}

#[test]
fn set_defines_a_symbol() {
    assert_eq!(ok("FOO SET 5\n\tDB FOO\n", 0), vec![5]);
}

#[test]
fn set_resolves_forward_references() {
    // OS3BDOS's `bootf set bios+3*0` runs before `bios equ ...` at the
    // end of the module — SET must resolve like EQU (deferred to pass
    // two, when every symbol is known). FWD=100h: JMP FWD is C3 00 01,
    // FWD/2 = 80h. (Not `L`: the DRI reserved symbols include L=5.)
    assert_eq!(
        ok("JMP FWD\nFWD SET 100h\n\tDB FWD/2\n", 0),
        vec![0xC3, 0x00, 0x01, 0x80]
    );
}

#[test]
fn reserved_register_letters_and_stripped_dollars() {
    // TV1/CHAR1 in AS4SEAR.ASM: the single-character reserved symbols
    // are register encodings (A=7, B=0, ..., M=6) — OS3BDOS writes
    // `arech equ b` and the shipped CPM.SYS's seek routine pushes B, D,
    // H (C5 D5 E5 at its 0xC10).
    assert_eq!(ok("\tMVI A,B\n", 0), vec![0x3E, 0x00]);
    // TDOLL (AS2SCAN.ASM) strips `$` inside names and numbers: `FO$O`
    // is FOO, `1110$0000b` is 11100000b = E0h (OS2CCP's overflow mask).
    assert_eq!(ok("FO$O EQU 5\n\tDB FO$O\n", 0), vec![5]);
    assert_eq!(ok("\tDB 1110$0000b\n", 0), vec![0xE0]);
}

#[test]
fn ds_word_and_byte_keywords() {
    assert_eq!(ok("\tDS WORD\n", 0).len(), 2);
    assert_eq!(ok("\tDS BYTE\n", 0).len(), 1);
    assert_eq!(ok("\tds\tword\n", 0).len(), 2);
    // A labelled DS keeps working with a keyword size.
    assert_eq!(ok("P\tDS WORD\n\tDB P+1\n", 0), vec![0, 0, 1]);
}

#[test]
fn os2ccp_assembles_into_the_ccp_slot() {
    let bytes = ok(&cpm_src("OS2CCP.ASM"), 0xE400);
    // The CCP must fit its 800h slot (E400h..EBFFh) and start with a jmp.
    assert!(
        bytes.len() <= 0x800,
        "CCP is {} bytes, slot is 0x800",
        bytes.len()
    );
    assert_eq!(bytes[0], 0xC3, "CCP must start with a jmp");
}

#[test]
fn os3bdos_assembles_and_lands_the_bios_at_fa00() {
    let bytes = ok(&cpm_src("OS3BDOS.ASM"), 0xEC00);
    // OS3BDOS ends with `bios equ ($ and 0ff00h)+100h`: for the BIOS to
    // land at FA00h (GOAL.md), the module must end in F9xx — i.e. its
    // length from EC00h must be 0xD00..0xDFF.
    assert!(
        (0xD00..=0xDFF).contains(&bytes.len()),
        "BDOS is {} bytes from EC00h — `bios equ` would not land at FA00h",
        bytes.len()
    );
}

#[test]
fn bios_assembles_into_its_disk_slot_with_the_documented_tables() {
    let bytes = ok(&cpm_src("BIOS.ASM"), 0xFA00);
    // On disk the BIOS gets 6 sectors (FA00h..FD00h); the work areas
    // above it are RAM, so the emitted module must fit the disk slot.
    assert!(
        bytes.len() <= 6 * 128,
        "BIOS is {} bytes, slot is 768",
        bytes.len()
    );
    // 17 three-byte jmp vectors (BOOT first, per the Alteration Guide).
    for i in 0..17 {
        assert_eq!(bytes[i * 3], 0xC3, "vector {} is not a jmp", i);
    }
    // Tables: 4 disk parameter headers (64 bytes) after the vectors,
    // then the skew table, then the disk parameter block.
    let t = 51 + 64;
    assert_eq!(&bytes[t..t + 26], &TRANS[..], "skew table mismatch");
    let d = t + 26;
    assert_eq!(
        &bytes[d..d + 15],
        &DPBLK[..],
        "disk parameter block mismatch"
    );
}
