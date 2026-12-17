//! TDD for the K-cursor item's render leg: the headless picture must flash
//! attribute bit 7 — GOAL "Flashing cells swap ink and paper every 16
//! frames" — the tty redraw's semantics (spectrum.rs `redraw`: swap ink/paper
//! on `attr&0x80 && (frame/16)%2==1`) ported to render_frame, so the ROM's
//! flashing K cursor flashes in the screenshot. Red on the old render_frame
//! (no flash phase, no frame parameter — will not compile).

use i8080_cli::spectrum::render_frame;
use i8080_core::{Bus, SpectrumBus};

/// The pixel row y, byte column x address — GOAL's interleaved layout.
fn screen_addr(x: u16, y: u16) -> u16 {
    0x4000 | ((y & 0xC0) << 5) | ((y & 0x07) << 8) | ((y & 0x38) << 2) | x
}

/// One pixel of the 352x288 RGB picture.
fn px(pixels: &[u8], x: u32, y: u32) -> (u8, u8, u8) {
    let i = ((y * 352 + x) * 3) as usize;
    (pixels[i], pixels[i + 1], pixels[i + 2])
}

#[test]
fn flashing_cell_swaps_ink_and_paper_every_16_frames() {
    let rom = include_bytes!("../../roms/48.rom");
    let mut bus = SpectrumBus::new(rom);
    // Cell (0,0): glyph 0x80 (leftmost pixel on, rest paper) and attribute
    // 0xB8 — flash bit 7 set, paper white (7), ink black (0).
    for row in 0..8u16 {
        bus.write(screen_addr(0, row), 0x80);
    }
    bus.write(0x5800, 0xB8);

    // Phase 0 (frame 0: (0/16)%2 == 0): ink black on paper white.
    let p0 = render_frame(&bus, 0);
    assert_eq!(
        px(&p0, 48, 48),
        (0, 0, 0),
        "phase 0: the glyph pixel is the ink (black)"
    );
    assert_eq!(
        px(&p0, 49, 48),
        (215, 215, 215),
        "phase 0: the rest of the cell is the paper (white)"
    );

    // Phase 1 (frame 16: (16/16)%2 == 1): ink and paper swap.
    let p1 = render_frame(&bus, 16);
    assert_eq!(
        px(&p1, 48, 48),
        (215, 215, 215),
        "phase 1: the glyph pixel is the swapped ink (white)"
    );
    assert_eq!(
        px(&p1, 49, 48),
        (0, 0, 0),
        "phase 1: the rest of the cell is the swapped paper (black)"
    );

    // Control: attribute bit 7 clear never swaps, at any phase.
    bus.write(0x5800, 0x38);
    let q0 = render_frame(&bus, 0);
    let q1 = render_frame(&bus, 16);
    assert_eq!(px(&q0, 48, 48), (0, 0, 0));
    assert_eq!(
        px(&q1, 48, 48),
        (0, 0, 0),
        "attr bit 7 clear: no swap in phase 1"
    );
}
