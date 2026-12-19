//! block_grid's screen mapping (QA re-open of the tty block-rendering fix):
//! the 64x24 block cells must read the machine's real bitmap — a 4-px-wide
//! cell at pixel column cx*4 lives in byte column (cx*4)/8 of GOAL's
//! interleaved screen — and its picture must agree cell-by-cell with the
//! headless screenshot `render_frame` makes (the QA requirement: the tty
//! redraw reproduces the headless picture). Expected values come from GOAL's
//! documented layout and the Unicode block-glyph names, not this build.

use i8080_cli::spectrum::{block_grid, render_frame, SpectrumMachine, BLOCK_COLS, SP48_ROM};
use i8080_core::Bus;

/// GOAL's documented palette (black, blue, red, magenta, green, cyan, yellow,
/// white; the 215/255 pair checks/px.py pins) — the RGB values of the screen
/// colours, bright form 255.
const PAL: [(u8, u8, u8); 8] = [
    (0, 0, 0),
    (0, 0, 215),
    (215, 0, 0),
    (215, 0, 215),
    (0, 215, 0),
    (0, 215, 215),
    (215, 215, 0),
    (215, 215, 215),
];
const PAL_BRIGHT: [(u8, u8, u8); 8] = [
    (0, 0, 0),
    (0, 0, 255),
    (255, 0, 0),
    (255, 0, 255),
    (0, 255, 0),
    (0, 255, 255),
    (255, 255, 0),
    (255, 255, 255),
];

/// The Unicode block glyph for a quadrant mask (TL=1 TR=2 BL=4 BR=8) — the
/// documented character names of U+2580-U+259F.
fn glyph(mask: u8) -> char {
    match mask {
        0 => ' ',
        1 => '\u{2598}',
        2 => '\u{259d}',
        4 => '\u{2596}',
        8 => '\u{2597}',
        3 => '\u{2580}',
        12 => '\u{2584}',
        5 => '\u{258c}',
        10 => '\u{2590}',
        15 => '\u{2588}',
        9 => '\u{259a}',
        6 => '\u{259e}',
        7 => '\u{259b}',
        11 => '\u{259c}',
        13 => '\u{2599}',
        _ => '\u{259f}',
    }
}

#[test]
fn byte_column_one_pixels_land_in_block_cells_two_and_three() {
    let mut m = SpectrumMachine::new(SP48_ROM);
    // GOAL's interleaved screen: byte column 1, pixel rows 0-7 →
    // 0x4000 | (y&7)<<8 | 1 (the (y&0x38)<<2 term is 0 for y < 8).
    for y in 0..8u16 {
        m.bus.write(0x4000 | (y << 8) | 1, 0xFF);
    }
    // attr cell (row 0, byte column 1): ink 7, paper 0.
    m.bus.write(0x5801, 0x07);
    let g = block_grid(&m.bus, 0);
    // Pixels 8-15 = block cells cx=2 (8-11) and cx=3 (12-15): full blocks.
    assert_eq!(g[2].glyph, glyph(15), "cell cx=2 covers pixels 8-11");
    assert_eq!(g[3].glyph, glyph(15), "cell cx=3 covers pixels 12-15");
    for cx in [0, 1, 4, 5, 63] {
        assert_eq!(
            g[cx].glyph, ' ',
            "cell cx={cx} covers pixels outside byte column 1"
        );
    }
}

#[test]
fn block_grid_agrees_cell_by_cell_with_headless_render_frame() {
    let mut m = SpectrumMachine::new(SP48_ROM);
    // The boot copyright screen, a live machine — the same run the headless
    // screenshot mode does (GOAL: `--headless --frames N --screenshot`).
    for _ in 0..100 {
        m.frame();
    }
    let frame = 100u64; // (100/16)%2 == 0: the non-flashing phase.
    let px = render_frame(&m.bus, frame);
    let g = block_grid(&m.bus, frame);
    let border = 48u32; // FRAME_W/FRAME_H/BORDER: 352x288 frame, 48 border.
    let fw = 352u32;
    let mut mismatched = 0;
    for cy in 0..24usize {
        for cx in 0..BLOCK_COLS {
            let attr = m.bus.peek(0x5800 + 32 * (cy as u16) + (cx as u16) / 2);
            let pal = if attr & 0x40 != 0 { &PAL_BRIGHT } else { &PAL };
            let paper = pal[usize::from((attr >> 3) & 7)];
            let mut mask = 0u8;
            for dy in 0..8u32 {
                for dx in 0..4u32 {
                    let idx =
                        ((border + cy as u32 * 8 + dy) * fw + border + cx as u32 * 4 + dx) * 3;
                    let on = px[idx as usize..idx as usize + 3] != [paper.0, paper.1, paper.2];
                    if on {
                        mask |= match (dy < 4, dx < 2) {
                            (true, true) => 1,
                            (true, false) => 2,
                            (false, true) => 4,
                            (false, false) => 8,
                        };
                    }
                }
            }
            if g[cy * BLOCK_COLS + cx].glyph != glyph(mask) {
                mismatched += 1;
            }
        }
    }
    assert_eq!(
        mismatched, 0,
        "block_grid must reproduce the headless screenshot cell-by-cell"
    );
}
