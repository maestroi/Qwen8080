//! The game picture adapts to the terminal (the fix item under M11 in
//! PLAN.md): the 112x64 braille picture plus the status line must fit the
//! real terminal size — GOAL "fills the terminal, centred", M10 "full-screen
//! and centred ... the ship sits at the bottom" — instead of a fixed 112x65
//! grid at every size, so the ship (grid rows 55-57) and the full picture
//! stay visible on small terminals like 80x24 and 100x40.
//!
//! Ground truth: the fix item's own check (a pty drive at 80x24 in which no
//! cursor-position escape may address a row above 24) and GOAL.md's display
//! contract; the ship rows are games/invaders.asm's playfield geometry.

use i8080_cli::{fit_grid, GRID_COLS, GRID_ROWS};

/// A grid whose row `r` is filled with the braille cell U+2800+r (a distinct
/// dot pattern per row), so per-row coverage can be asserted.
fn marked_grid() -> Vec<Vec<char>> {
    (0..GRID_ROWS)
        .map(|r| {
            std::iter::repeat_n(char::from_u32(0x2800 + r as u32).unwrap(), GRID_COLS).collect()
        })
        .collect()
}

#[test]
fn fit_grid_reserves_the_last_row_for_the_status_line() {
    // An 80x24 terminal: the picture area is 23 rows x 80 columns — the
    // status line owns terminal row 24 (the item's check: no cursor row
    // above 24 is ever addressed).
    let fitted = fit_grid(&marked_grid(), 80, 24);
    assert_eq!(
        fitted.len(),
        23,
        "picture rows = terminal rows - 1 (the status line owns the last)"
    );
    assert!(
        fitted.iter().all(|row| row.len() == 80),
        "every picture row is exactly terminal-wide"
    );
}

#[test]
fn fit_grid_keeps_the_ship_visible_at_80x24() {
    // The ship sits at grid rows 55-56 (cannon row 55, bar row 56 — the
    // bottom of the 64-row playfield). Ink ONLY there: the fitted picture
    // must show it in its bottom rows, so any mapping that skips the ship's
    // grid rows (point sampling jumps 54 -> 57 at 23 display rows) fails.
    let mut grid = vec![vec!['\u{2800}'; GRID_COLS]; GRID_ROWS];
    for row in grid.iter_mut().skip(55).take(2) {
        for c in row.iter_mut() {
            *c = '\u{2807}';
        }
    }
    let fitted = fit_grid(&grid, 80, 24);
    let bottom_ink: usize = fitted
        .iter()
        .skip(16)
        .flat_map(|row| row.iter())
        .filter(|&&c| c != '\u{2800}')
        .count();
    assert!(
        bottom_ink > 0,
        "the ship (grid rows 55-56) must be visible in the bottom rows at 80x24"
    );
}

#[test]
fn fit_grid_at_112x65_is_the_picture_unchanged() {
    // The standard layout: 112 columns x 64 rows + status row 65. Fitting
    // it must not change a cell — the fixed-grid contract the m10 checks
    // capture holds exactly at this size.
    let grid = marked_grid();
    assert_eq!(
        fit_grid(&grid, GRID_COLS as u16, (GRID_ROWS + 1) as u16),
        grid
    );
}

#[test]
fn fit_grid_on_a_larger_terminal_covers_every_grid_row() {
    // A terminal bigger than the picture (130x70): the picture scales up at
    // a uniform aspect (letterbox, centred on the spare axis) — every one of
    // the 64 grid rows appears at least once (GOAL "centred").
    let fitted = fit_grid(&marked_grid(), 130, 70);
    assert_eq!(fitted.len(), 69, "picture rows = terminal rows - 1");
    assert!(fitted.iter().all(|row| row.len() == 130));
    let all: Vec<char> = fitted.iter().flatten().copied().collect();
    for r in 0..GRID_ROWS {
        let mark = char::from_u32(0x2800 + r as u32).unwrap();
        assert!(
            all.contains(&mark),
            "grid row {r} must appear in the fitted picture"
        );
    }
}

#[test]
fn fit_grid_without_a_picture_area_is_empty() {
    // Degenerate sizes: a 1-row terminal leaves nothing but the status row,
    // a 0-row terminal (a pty with no winsize) nothing at all — main.rs
    // falls back to the fixed grid there.
    assert!(fit_grid(&marked_grid(), 80, 1).is_empty());
    assert!(fit_grid(&marked_grid(), 0, 0).is_empty());
    assert!(fit_grid(&marked_grid(), 0, 24).is_empty());
}

#[test]
fn play_at_80x24_never_addresses_a_row_above_the_terminal() {
    // The fix item's check as a cargo test: drive the shipped binary in an
    // 80x24 pty (checks/pty_drive.py) and assert no cursor-position escape
    // addresses a row above 24, while the status line still draws (the game
    // screen, not a crash).
    if std::process::Command::new("python3")
        .arg("--version")
        .output()
        .is_err()
    {
        eprintln!("python3 not available — skipping the pty drive");
        return;
    }
    let rom = std::path::Path::new("../games/invaders.bin");
    assert!(rom.exists(), "games/invaders.bin must be built (M9)");
    let cap = format!("/tmp/opencode/terminal-fit-e2e.txt-{}", std::process::id());
    let mut child = std::process::Command::new("python3")
        .args([
            "../checks/pty_drive.py",
            &cap,
            "6",
            "--",
            "sh",
            "-c",
            &format!(
                "stty rows 24 cols 80 2>/dev/null; exec {} play {}",
                env!("CARGO_BIN_EXE_i8080"),
                rom.display()
            ),
        ])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("python3 checks/pty_drive.py must run");
    use std::io::Write;
    child
        .stdin
        .as_mut()
        .expect("piped stdin")
        .write_all(b"sleep 2.5\n")
        .expect("write the drive action");
    drop(child.stdin.take());
    let status = child.wait().expect("wait for pty_drive");
    // rc 2 = the drive's timeout kill of the still-running game: expected.
    assert!(
        status.code().is_some_and(|c| c == 0 || c == 2),
        "pty_drive exited {:?}",
        status.code()
    );
    let data = std::fs::read(&cap).expect("the capture must exist");
    let mut maxrow: u32 = 0;
    let mut rows_seen = 0usize;
    let mut i = 0;
    while i + 2 < data.len() {
        if data[i] == 0x1b && data[i + 1] == b'[' {
            let mut j = i + 2;
            let mut n = 0u32;
            let mut digits = 0;
            while j < data.len() && data[j].is_ascii_digit() {
                n = n
                    .saturating_mul(10)
                    .saturating_add(u32::from(data[j] - b'0'));
                digits += 1;
                j += 1;
            }
            if digits > 0
                && j + 2 < data.len()
                && data[j] == b';'
                && data[j + 1] == b'1'
                && data[j + 2] == b'H'
            {
                rows_seen += 1;
                maxrow = maxrow.max(n);
                i = j + 3;
                continue;
            }
        }
        i += 1;
    }
    assert!(
        rows_seen > 0,
        "the game must address cursor rows (a screen, not a crash)"
    );
    assert!(
        data.windows(15).any(|w| w == b"C coin  1 start".as_slice()),
        "the status line must draw (the game screen, not a crash)"
    );
    assert!(
        maxrow <= 24,
        "at 80x24 no cursor row may exceed 24, saw {maxrow}"
    );
}
