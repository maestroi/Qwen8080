//! M1 — the SpectrumBus: the 48K memory map, the ULA ports (border OUT,
//! keyboard IN with the A8-A15 half-row select) and the one-interrupt-per-
//! 69888-T-state frame. Ground truth: GOAL "Facts about the target" and the
//! 48K reference's Port 0xfe section (the 0xBF/0xFF IN results).

use i8080_core::{Bus, SpectrumBus, SP_FRAME_TSTATES};

fn bus() -> SpectrumBus {
    SpectrumBus::new(&[0u8; 0x4000])
}

#[test]
fn rom_at_zero_ram_above() {
    let rom = vec![0xAAu8; 0x4000];
    let mut b = SpectrumBus::new(&rom);
    assert_eq!(b.read(0x0000), 0xAA);
    assert_eq!(b.read(0x3FFF), 0xAA);
    b.write(0x0000, 0x55); // ROM writes ignored
    assert_eq!(b.read(0x0000), 0xAA);
    assert_eq!(b.read(0x4000), 0x00); // RAM zeroed at power-on
    b.write(0x4000, 0x77);
    assert_eq!(b.read(0x4000), 0x77);
    b.write(0xFFFF, 0x11);
    assert_eq!(b.read(0xFFFF), 0x11);
    assert_eq!(b.peek(0x3FFF), 0xAA);
}

#[test]
fn border_out_even_ports() {
    let mut b = bus();
    assert_eq!(b.border(), 0); // power-on border black
    b.out_port16(0x00FE, 0x03); // the ROM's border OUT
    assert_eq!(b.border(), 3);
    b.out_port16(0x00FE, 0x1F); // bits 3-4 (sound) ignored, bits 0-2 kept
    assert_eq!(b.border(), 7);
    b.out_port16(0x00FF, 0x02); // odd port: not the ULA
    assert_eq!(b.border(), 7);
}

#[test]
fn keyboard_in_half_rows() {
    let mut b = bus();
    // No keys, no tape: bits 0-4 = 1, bits 5/7 = 1, EAR (bit 6) = 1.
    // The 48K reference's own example reads 0xFF/0xBF with no key down.
    assert_eq!(b.in_port16(0xFEFE), 0xFF);
    assert_eq!(b.in_port16(0x7FFE), 0xFF);
    // Odd port: open bus.
    assert_eq!(b.in_port16(0x00FF), 0xFF);
    // Z pressed: row A8 (high byte 0xFE), bit 1 -> bit 1 reads 0.
    b.set_key(0, 1, true);
    assert_eq!(b.in_port16(0xFEFE), !0x02);
    // ... and only that row sees it (AND semantics need the row selected).
    assert_eq!(b.in_port16(0xFDFE), 0xFF);
    b.set_key(0, 1, false);
    assert_eq!(b.in_port16(0xFEFE), 0xFF);
    // SPACE on row A15 (high byte 0x7F), bit 0.
    b.set_key(7, 0, true);
    assert_eq!(b.in_port16(0x7FFE), !0x01);
    // High byte 0x00 selects every row: the AND shows the pressed key
    // (the 48K reference's "XOR A/IN A,(FE)" example).
    assert_eq!(b.in_port16(0x00FE), !0x01);
    // EAR quiet reads 1; a tape pulling it reads 0.
    b.set_ear(false);
    assert_eq!(b.in_port16(0xFEFE) & 0x40, 0);
    b.set_ear(true);
    assert_eq!(b.in_port16(0xFEFE), 0xFF);
}

#[test]
fn one_interrupt_per_frame() {
    assert_eq!(SP_FRAME_TSTATES, 69_888); // (64+192+56) x 224, GOAL
    let mut b = bus();
    b.note_cycles(SP_FRAME_TSTATES - 1);
    assert!(b.take_irq().is_none());
    b.note_cycles(SP_FRAME_TSTATES); // first frame boundary
    assert_eq!(b.take_irq(), Some(0x38));
    assert!(b.take_irq().is_none());
    b.note_cycles(3 * SP_FRAME_TSTATES); // two more boundaries crossed
    assert_eq!(b.take_irq(), Some(0x38));
    assert!(b.take_irq().is_none());
}
