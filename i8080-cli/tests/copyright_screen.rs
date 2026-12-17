//! M1b: the boot copyright screen, read back from the rendered pixels against
//! the ROM's own ground truth — the string at 0x1538 (the printer skips its
//! first marker byte 0xa0, masks each char with 0x7F and stops after the byte
//! with bit 7 set) and the character set the printer itself fetches glyphs
//! from (0x3C00 + code * 8, the same bytes as 0x3D00 + (code - 0x20) * 8).
//!
//! The display file stores one pre-rendered glyph row per (pixel row, byte
//! column) — GOAL "Facts about the target": a pixel row y and byte column x
//! are at `0x4000 | (y & 0xC0) << 5 | (y & 0x07) << 8 | (y & 0x38) << 2 | x`
//! — so the picture must show those rows' bits directly. White screen, black
//! ink (the printer's attribute 0x38; GOAL's palette 215/255).

/// The pixel row y, byte column x address — GOAL's interleaved layout.
fn screen_addr(x: u16, y: u16) -> u16 {
    0x4000 | ((y & 0xC0) << 5) | ((y & 0x07) << 8) | ((y & 0x38) << 2) | x
}

#[test]
fn boot_shows_the_copyright_line() {
    let rom = include_bytes!("../../roms/48.rom");

    // The characters the ROM prints, derived from the ROM itself: from 0x1539
    // (the printer skips the 0xa0 marker at 0x1538), each byte & 0x7F, up to
    // and including the first byte with bit 7 set.
    let mut chars: Vec<u8> = Vec::new();
    let mut i = 0x1539usize;
    while i < rom.len() {
        let b = rom[i];
        chars.push(b & 0x7F);
        if b & 0x80 != 0 {
            break;
        }
        i += 1;
    }
    assert_eq!(chars.len(), 28, "the copyright string is 28 characters");

    let mut machine = i8080_cli::spectrum::SpectrumMachine::new(rom);
    for _ in 0..100 {
        machine.frame();
    }
    let pixels = i8080_cli::spectrum::render_frame(&machine.bus, 100);
    let w = 352usize;
    let border = 48usize;

    // The printer's attribute for the line: white paper, black ink.
    let paper = [215u8, 215, 215];
    let ink = [0u8, 0, 0];
    for (cx, &c) in chars.iter().enumerate() {
        // The glyph the printer fetched for this character: the ROM's charset
        // at 0x3C00 + c * 8.
        let base = 0x3C00 + usize::from(c) * 8;
        for row in 0..8u16 {
            let y = 23 * 8 + row;
            // The display byte at this scanline must be the glyph row itself.
            let glyph_row = machine.bus.peek(screen_addr(cx as u16, y));
            assert_eq!(
                glyph_row,
                rom[base + usize::from(row)],
                "cell ({cx}, 23) scanline {y}: display byte is not the glyph row"
            );
            for dx in 0..8u16 {
                let idx = ((border + y as usize) * w + border + cx * 8 + dx as usize) * 3;
                let expect = if (rom[base + usize::from(row)] >> (7 - u32::from(dx))) & 1 != 0 {
                    ink
                } else {
                    paper
                };
                assert_eq!(
                    [pixels[idx], pixels[idx + 1], pixels[idx + 2]],
                    expect,
                    "cell ({cx}, 23) scanline {y} pixel {dx}"
                );
            }
        }
    }
}
