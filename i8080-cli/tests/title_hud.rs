//! T1 (mirrored game text): the attract title must READ "SPACE INVADERS".
//!
//! The FONT table in games/invaders.asm stores each 5-bit glyph row in some
//! bit order; DRAWBITS consumes bit 0 first, into the leftmost cell (RAR
//! pulls bit 0 into the carry), and the FONT comment promises "bit i = cell
//! i left to right". With the rows stored the other way (T1), every
//! asymmetric glyph renders mirrored: E's stem lands on the right, C opens
//! left, N's diagonal reverses — the title is unreadable.
//!
//! Ground truth — hardcoded readable reference, NOT this program's output:
//! the classic 5x7 letterforms of "SPACE INVADERS" below, written as a
//! person reads them (E stem LEFT, C opening RIGHT, N diagonal upper-left to
//! lower-right). The same shapes are hardcoded in checks/title_hud.py, which
//! decodes the same title out of a real pty capture of the shipped binary.
//! A mirrored font cannot match these shapes, so this test is red on the
//! pre-fix source and green once the FONT rows follow their own comment.
//!
//! Layout ground truth: games/invaders.asm DRAWTITLE draws TITLEMSG at col
//! 14, game row 6; each char is a 5x7 cell glyph with a 6-cell advance;
//! game row r renders as braille grid row r (ROWTAB puts game row r at VRAM
//! row 63-r; render_grid reads VRAM row 0 as the grid bottom), and a lit
//! cell is any braille other than U+2800 (PSET writes VRAM 0FFh).

use i8080_cli::{render_grid, Machine};

/// Readable 5x7 letterforms (external reference), as `.`/`#` rows.
fn ref_glyph(ch: char) -> [&'static str; 7] {
    match ch {
        'S' => [
            ".###.", "#...#", "#....", ".####", "#....", "#...#", ".###.",
        ],
        'P' => [
            "####.", "#...#", "#...#", "####.", "#....", "#....", "#....",
        ],
        'A' => [
            ".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#",
        ],
        'C' => [
            ".###.", "#...#", "#....", "#....", "#....", "#...#", ".###.",
        ],
        'E' => [
            "#####", "#....", "#....", "####.", "#....", "#....", "#####",
        ],
        'I' => [
            ".###.", "..#..", "..#..", "..#..", "..#..", "..#..", ".###.",
        ],
        'N' => [
            "#...#", "##..#", "#.#.#", "#..##", "#...#", "#...#", "#...#",
        ],
        'V' => [
            "#...#", "#...#", "#...#", "#...#", "#...#", ".#.#.", "..#..",
        ],
        'D' => [
            "####.", "#...#", "#...#", "#...#", "#...#", "#...#", "####.",
        ],
        'R' => [
            "####.", "#...#", "#...#", "####.", "#.#..", "#..#.", "#...#",
        ],
        ' ' => [
            ".....", ".....", ".....", ".....", ".....", ".....", ".....",
        ],
        other => panic!("no reference glyph for {other:?}"),
    }
}

fn game_machine() -> Machine {
    let src = std::fs::read_to_string("../games/invaders.asm")
        .unwrap_or_else(|e| panic!("games/invaders.asm must be committed: {e}"));
    let rom = i8080_asm::assemble(&src, 0x0000).unwrap_or_else(|e| {
        panic!(
            "games/invaders.asm must assemble: line {}: {}",
            e.line, e.msg
        )
    });
    Machine::new(&rom)
}

/// The title region (game rows 6-12, cols 14-96) as 7 rows of '#'/'.',
/// read left to right — the convention FONT's comment states and DRAWBITS
/// implements (bit 0 = leftmost cell).
fn title_region(grid: &[Vec<char>]) -> Vec<String> {
    const TITLE: &str = "SPACE INVADERS";
    (0..7)
        .map(|r| {
            (0..TITLE.chars().count() * 6 - 1)
                .map(|c| {
                    if grid[6 + r][14 + c] == '\u{2800}' {
                        '.'
                    } else {
                        '#'
                    }
                })
                .collect()
        })
        .collect()
}

fn art(rows: &[String]) -> String {
    rows.join("\n")
}

#[test]
fn the_attract_title_reads_space_invaders() {
    let mut m = game_machine();
    // The attract screen draws the title once at startup and keeps it (the
    // blink only touches the coin line); a few frames settle it.
    for _ in 0..10 {
        m.frame();
    }
    let grid = render_grid(&m.bus);
    let region = title_region(&grid);
    assert!(
        region.iter().any(|row| row.contains('#')),
        "the title region is blank — the attract title was never drawn"
    );
    let title = "SPACE INVADERS";
    let mut mismatches = Vec::new();
    for (i, ch) in title.chars().enumerate() {
        let want = ref_glyph(ch);
        let got: Vec<String> = (0..7)
            .map(|r| region[r][i * 6..i * 6 + 5].to_string())
            .collect();
        let want_rows: Vec<&str> = want.to_vec();
        if got != want_rows {
            mismatches.push(format!(
                "char {i} {ch:?}:\n  got:\n{}\n  want:\n{}",
                got.join("\n"),
                want_rows.join("\n")
            ));
        }
    }
    assert!(
        mismatches.is_empty(),
        "the braille title does not read {title:?} (T1: mirrored FONT rows \
         render every asymmetric glyph backwards).\n{}\nwhole region:\n{}",
        mismatches.join("\n"),
        art(&region)
    );
}
