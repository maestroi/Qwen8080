//! The tty's coloured text-block renderer (fix item, ux): the terminal
//! session must draw the machine's real picture — the bitmap pixels with the
//! attribute colours — as block glyphs, the same picture `render_frame` makes
//! for the headless screenshot. Expected glyph/colour values come from GOAL's
//! documented layout (screen 0x4000 interleaved, attributes 0x5800: ink bits
//! 0-2, paper bits 3-5, bright bit 6, flash bit 7), not from this build's
//! output.

use i8080_cli::spectrum::{block_grid, SpectrumMachine, BLOCK_COLS, BLOCK_ROWS, SP48_ROM};
use i8080_core::Bus;

fn machine() -> SpectrumMachine {
    SpectrumMachine::new(SP48_ROM)
}

#[test]
fn grid_shape_is_64_by_24() {
    let m = machine();
    let g = block_grid(&m.bus, 0);
    assert_eq!(g.len(), BLOCK_COLS * BLOCK_ROWS);
    assert_eq!(BLOCK_COLS, 64);
    assert_eq!(BLOCK_ROWS, 24);
}

#[test]
fn untouched_screen_is_blank_spaces() {
    let m = machine();
    let g = block_grid(&m.bus, 0);
    assert!(
        g.iter().all(|c| c.glyph == ' '),
        "blank screen must be spaces"
    );
}

#[test]
fn top_half_pixels_draw_upper_half_block_with_attr_colour() {
    let mut m = machine();
    // y=0..3 of byte column 0 (screen_addr(0, y) = 0x4000 | (y&7)<<8):
    for dy in 0..4u16 {
        m.bus.write(0x4000 | dy << 8, 0xFF);
    }
    // attr cell (0,0): ink = 2 (red), paper = 0 (black) — GOAL's attr byte.
    m.bus.write(0x5800, 0x02);
    let g = block_grid(&m.bus, 0);
    let c = g[0];
    assert_eq!(c.glyph, '\u{2580}', "top half filled = UPPER HALF BLOCK");
    assert_eq!((c.ink, c.paper, c.bright), (2, 0, false));
}

#[test]
fn all_eight_rows_draw_full_block() {
    let mut m = machine();
    for dy in 0..8u16 {
        m.bus.write(0x4000 | dy << 8, 0xFF);
    }
    m.bus.write(0x5800, 0x07);
    let g = block_grid(&m.bus, 0);
    assert_eq!(g[0].glyph, '\u{2588}', "all pixels on = FULL BLOCK");
}

#[test]
fn bottom_half_pixels_draw_lower_half_block() {
    let mut m = machine();
    for dy in 4..8u16 {
        m.bus.write(0x4000 | dy << 8, 0xFF);
    }
    let g = block_grid(&m.bus, 0);
    assert_eq!(g[0].glyph, '\u{2584}', "bottom half = LOWER HALF BLOCK");
}

#[test]
fn left_two_pixels_draw_left_half_block() {
    let mut m = machine();
    for dy in 0..8u16 {
        m.bus.write(0x4000 | dy << 8, 0xC0); // bits 7-6 = x0..1
    }
    let g = block_grid(&m.bus, 0);
    assert_eq!(g[0].glyph, '\u{258c}', "left half = LEFT HALF BLOCK");
}

#[test]
fn flashing_cell_swaps_ink_and_paper_every_16_frames() {
    let mut m = machine();
    // attr: flash + bright? no: flash, paper = 1 (blue), ink = 7 (white).
    m.bus.write(0x5800, 0x80 | (1 << 3) | 7);
    let g0 = block_grid(&m.bus, 0);
    assert_eq!((g0[0].ink, g0[0].paper), (7, 1), "frame 0: no swap");
    let g16 = block_grid(&m.bus, 16);
    assert_eq!(
        (g16[0].ink, g16[0].paper),
        (1, 7),
        "frame 16: flash phase swaps ink and paper (render_frame's rule)"
    );
}

#[test]
fn bright_attr_is_reported() {
    let mut m = machine();
    m.bus.write(0x5800, 0x40 | 2);
    let g = block_grid(&m.bus, 0);
    assert!(g[0].bright);
}
