//! The tty's block picture must be the headless picture at block resolution
//! on a real game screen (the QA re-open of the tty blocks fix demanded the
//! capture compared against `--headless --frames N --screenshot`): every
//! block cell's glyph is the OR of the quadrants holding any ink pixel — the
//! coarseness block glyphs carry — and `render_frame`'s pixels are exactly
//! the bitmap bits in the attribute colours. Both renderers are pinned
//! against the same source (GOAL's interleaved layout), so a mapping bug
//! (the pre-fix pixel-column-as-byte-column read) mismatches here on the
//! Castaway title screen, not only on the boot screen. Needs the fetched
//! Castaway fixture; SKIPs without it.

use i8080_cli::spectrum::{block_grid, render_frame, run_tape_to_machine, BLOCK_COLS, SP48_ROM};

/// GOAL's documented palette (the 215/255 pair checks/px.py pins); the bright
/// form is 255.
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

/// GOAL's screen byte address (the interleaved layout).
fn screen_addr(x: u16, y: u16) -> u16 {
    0x4000 | ((y & 0xC0) << 5) | ((y & 0x07) << 8) | ((y & 0x38) << 2) | x
}

#[test]
fn block_grid_and_render_frame_agree_with_the_bitmap_on_the_title_screen() {
    let tap = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../fixtures/castaway/castaway/castawy.tap");
    if !tap.is_file() {
        eprintln!("SKIP: fixtures/castaway not fetched");
        return;
    }
    // The frame the tty session's capture was compared at (45 s of the
    // real-time pace): the title screen with the logo's fine patterns.
    let frames = 2250u64;
    let m = run_tape_to_machine(SP48_ROM, frames, &tap).unwrap();
    let px = render_frame(&m.bus, frames);
    let grid = block_grid(&m.bus, frames);
    let flash = (frames / 16) % 2 == 1;
    let border = 48usize;
    let fw = 352usize;
    let mut bad_glyph = Vec::new();
    let mut bad_pixel = Vec::new();
    for cy in 0..24usize {
        for cx in 0..BLOCK_COLS {
            let attr = m.bus.peek(0x5800 + 32 * cy as u16 + (cx as u16) / 2);
            let pal = if attr & 0x40 != 0 { &PAL_BRIGHT } else { &PAL };
            let mut ink = pal[usize::from(attr & 7)];
            let mut paper = pal[usize::from((attr >> 3) & 7)];
            if attr & 0x80 != 0 && flash {
                std::mem::swap(&mut ink, &mut paper);
            }
            let mut mask = 0u8;
            for dy in 0..8usize {
                let y = (cy * 8 + dy) as u16;
                for dx in 0..4usize {
                    let x = (cx * 4 + dx) as u16;
                    let on = (m.bus.peek(screen_addr(x >> 3, y)) >> (7 - (x & 7))) & 1 != 0;
                    if on {
                        mask |= match (dy < 4, dx < 2) {
                            (true, true) => 1,
                            (true, false) => 2,
                            (false, true) => 4,
                            (false, false) => 8,
                        };
                    }
                    let i = ((border + cy * 8 + dy) * fw + border + cx * 4 + dx) * 3;
                    let want = if on { ink } else { paper };
                    if px[i..i + 3] != [want.0, want.1, want.2] {
                        bad_pixel.push((cy, cx));
                    }
                }
            }
            if grid[cy * BLOCK_COLS + cx].glyph != glyph(mask) {
                bad_glyph.push((cy, cx, glyph(mask), grid[cy * BLOCK_COLS + cx].glyph));
            }
        }
    }
    assert!(
        bad_glyph.is_empty(),
        "block_grid != the bitmap's quadrant masks on {} cells, first: {:?}",
        bad_glyph.len(),
        &bad_glyph[..bad_glyph.len().min(8)]
    );
    assert!(
        bad_pixel.is_empty(),
        "render_frame != the bitmap's colours on {} pixels, first: {:?}",
        bad_pixel.len(),
        &bad_pixel[..bad_pixel.len().min(8)]
    );
}
