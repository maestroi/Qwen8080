//! M3a-2k — the z80doc `.incheck` gate's port-0xFE read. The fixture's own
//! source pins the author's 48K's quiet IN(0xFE) to 0xBF: main.asm's gate is
//! `xor a; in a,(0xfe); cp 0xbf` ("just MIC bit is zero") and the mismatch
//! path prints "Expected:BF"; changes.txt 1.1 ("Avoid and report any IN
//! related tests if the IN(0xFE) value doesn't match the expected one") makes
//! the match a suite requirement for `Result: all tests passed.`. The 48K
//! reference's Port 0xfe section says bit 6's value is "not trivial" (real
//! machines show 191/255 alternating with the last OUT's bits 3/4 — the
//! shared ULA pin 28); GOAL excludes the MIC/EAR speaker circuitry, and the
//! fixture's stable 0xBF observation (his suite passed the gate on his real
//! machine) settles the quiet value at bit 6 = 0. Our bus must read 0xBF when
//! quiet by its own state — not by the tape feed's stale post-tape level,
//! which is data-dependent (the z80doc tap's last block happens to leave it
//! low; another tape's could leave it high and fail the gate).

use i8080_core::{Bus, SpectrumBus};

fn bus() -> SpectrumBus {
    SpectrumBus::new(&[0u8; 0x4000])
}

#[test]
fn in_fe_quiet_reads_bf() {
    let mut b = bus();
    // No keys, no tape: the gate's all-rows select (A = 0) reads the
    // author's machine's 0xBF ("Expected:BF").
    assert_eq!(b.in_port16(0x00FE), 0xBF);
    // Any single-row select reads the same quiet value (no keys pressed).
    assert_eq!(b.in_port16(0xFEFE), 0xBF);
    assert_eq!(b.in_port16(0x7FFE), 0xBF);
}

#[test]
fn in_fe_tape_high_reads_ff() {
    let mut b = bus();
    // A playing tape pulling EAR high reads bit 6 = 1 (the feed drives it).
    b.set_ear(true);
    assert_eq!(b.in_port16(0x00FE), 0xFF);
    // Quiet again: back to the author's machine's 0xBF.
    b.set_ear(false);
    assert_eq!(b.in_port16(0x00FE), 0xBF);
}
