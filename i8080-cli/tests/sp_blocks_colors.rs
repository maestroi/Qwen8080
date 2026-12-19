//! The tty's cell colours are the machine's own: truecolor SGR carrying the
//! exact Spectrum palette RGB, so tmux/kitty show red for red (QA 2026-12-19:
//! 16-colour SGR indices ride the terminal's xterm-order palette and the red
//! planet rendered green, the magenta dome yellow).
use i8080_cli::spectrum::{cell_sgr, BlockCell};

#[test]
fn bright_red_on_black_is_truecolor_spectrum_red() {
    let c = BlockCell {
        glyph: '█',
        ink: 2,
        paper: 0,
        bright: true,
    };
    assert_eq!(cell_sgr(&c), "\x1b[0;38;2;255;0;0;48;2;0;0;0m");
}

#[test]
fn normal_magenta_on_cyan_is_truecolor_spectrum_pair() {
    let c = BlockCell {
        glyph: ' ',
        ink: 3,
        paper: 5,
        bright: false,
    };
    assert_eq!(cell_sgr(&c), "\x1b[0;38;2;215;0;215;48;2;0;215;215m");
}

#[test]
fn every_ink_paper_pair_carries_its_palette_rgb() {
    let dim = [
        (0, 0, 0),
        (0, 0, 215),
        (215, 0, 0),
        (215, 0, 215),
        (0, 215, 0),
        (0, 215, 215),
        (215, 215, 0),
        (215, 215, 215),
    ];
    let brt = [
        (0, 0, 0),
        (0, 0, 255),
        (255, 0, 0),
        (255, 0, 255),
        (0, 255, 0),
        (0, 255, 255),
        (255, 255, 0),
        (255, 255, 255),
    ];
    for (bright, pal) in [(false, &dim), (true, &brt)] {
        for ink in 0..8u8 {
            for paper in 0..8u8 {
                let (ir, ig, ib) = pal[usize::from(ink)];
                let (pr, pg, pb) = pal[usize::from(paper)];
                let c = BlockCell {
                    glyph: ' ',
                    ink,
                    paper,
                    bright,
                };
                assert_eq!(
                    cell_sgr(&c),
                    format!("\x1b[0;38;2;{ir};{ig};{ib};48;2;{pr};{pg};{pb}m"),
                    "ink {ink} paper {paper} bright {bright}"
                );
            }
        }
    }
}
