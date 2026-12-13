//! M10 integration tests: the braille renderer's layout ground truth.
//!
//! GOAL.md "Display in a terminal": "draw the 224x256 picture upright with
//! braille characters (2x4 dots per character), so it takes 112 columns x 64
//! rows"; "Video byte 2400 is the lower-left corner and 3FFF the upper-right"
//! (the monitor is rotated 90° counter-clockwise, so the picture a person
//! sees is 224 wide and 256 tall). Unicode braille (the documented standard
//! behind U+2800-U+28FF): bit n-1 of the character raises dot n; dot 1 is the
//! top-left dot, dots 2-4 run down the left column, dots 5-8 down the right
//! column — so a byte's bit i is exactly one of the cell's 8 dots, and
//! 0x2800 + byte is the character showing all eight dots of the byte's
//! pattern. Every one of the 224x256 pixels maps to one dot: 112*64*8 =
//! 224*256, nothing dropped or merged.

use i8080_cli::{render_grid, GRID_COLS, GRID_ROWS};
use i8080_core::{Bus, SiBus};

fn grid_with(set: &[(u16, u8)]) -> Vec<Vec<char>> {
    let mut bus = SiBus::new(&[]);
    for &(addr, v) in set {
        bus.write(addr, v);
    }
    render_grid(&bus)
}

#[test]
fn grid_is_112_columns_by_64_rows() {
    let grid = grid_with(&[]);
    assert_eq!(grid.len(), GRID_ROWS);
    assert_eq!(grid[0].len(), GRID_COLS);
    assert_eq!((GRID_COLS, GRID_ROWS), (112, 64));
    assert!(
        grid.iter().all(|row| row.iter().all(|&c| c == '\u{2800}')),
        "a blank video RAM must render as blank braille cells (U+2800)"
    );
}

#[test]
fn byte_2400_is_the_lower_left_cell_and_3fff_the_upper_right() {
    // GOAL.md: "Video byte 2400 is the lower-left corner and 3FFF the
    // upper-right."
    let grid = grid_with(&[(0x2400, 0xFF)]);
    assert_eq!(
        grid[GRID_ROWS - 1][0],
        '\u{28FF}',
        "byte 2400 lights the lower-left 2x4 cell (all eight dots)"
    );
    let grid = grid_with(&[(0x3FFF, 0xFF)]);
    assert_eq!(
        grid[0][GRID_COLS - 1],
        '\u{28FF}',
        "byte 3FFF lights the upper-right 2x4 cell"
    );
    // The row stride is 112 cells: the byte above 2400 is one grid row up.
    let grid = grid_with(&[(0x2400 + 112, 0xFF)]);
    assert_eq!(
        grid[GRID_ROWS - 2][0],
        '\u{28FF}',
        "VRAM row 1 is the grid row above the bottom"
    );
    // And the column stride is 1 cell: 2401 sits right of 2400.
    let grid = grid_with(&[(0x2401, 0xFF)]);
    assert_eq!(grid[GRID_ROWS - 1][1], '\u{28FF}');
}

#[test]
fn byte_bits_are_the_eight_dots_of_the_cell() {
    // Unicode braille: bit i (value 1<<i) raises dot i+1; dot 1 is the
    // top-left dot of the 2x4 cell. A byte is exactly one cell's pattern.
    let grid = grid_with(&[(0x2400, 0x01)]);
    assert_eq!(grid[GRID_ROWS - 1][0], '\u{2801}', "bit 0 = dot 1");
    let grid = grid_with(&[(0x2400, 0x80)]);
    assert_eq!(grid[GRID_ROWS - 1][0], '\u{2880}', "bit 7 = dot 8");
    let grid = grid_with(&[(0x2400, 0x21)]);
    assert_eq!(grid[GRID_ROWS - 1][0], '\u{2821}', "bits 0 and 5");
}
