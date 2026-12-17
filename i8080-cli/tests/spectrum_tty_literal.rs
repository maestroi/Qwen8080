//! The fix item's play, typed literally: `10 PRINT "HELLO"` ENTER `RUN` ENTER
//! in a real terminal must print `HELLO` and the report `0 OK, 10:1` — the
//! word `PRINT` typed letter by letter in K mode enters the PRINT keyword
//! with no `RINT` garbage, the spaces type as spaces, ENTER stores the line.
//! Ground truth: the GOAL outcome-1 verdict strings read back out of the
//! captured pty stream (the product's own picture); the old tty typed the
//! upper-case word as CAPS chords (literal `PRINT` characters, no keyword),
//! so the line never stored/ran — this test is red on the old code and green
//! on the rework.
//! Driven through checks/pty_drive.py (the repo's pty driver), never hand keys.

use std::process::Command;

/// Walk the emitted stream placing every character where the cursor stands
/// into `grid`, calling `hit` per placement (the ANSI colours carry no text).
fn walk<F>(bytes: &[u8], grid: &mut Vec<Vec<char>>, hit: &mut F)
where
    F: FnMut(&mut Vec<Vec<char>>, usize, usize, char),
{
    let s = String::from_utf8_lossy(bytes).into_owned();
    let mut row = 0usize;
    let mut col = 0usize;
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\x1b' {
            if row < 24 && col < 32 {
                grid[row][col] = c;
                hit(grid, row, col, c);
                col += 1;
            }
            continue;
        }
        if it.peek() == Some(&'[') {
            it.next();
            let mut params = String::new();
            let mut final_byte = '\0';
            for c in it.by_ref() {
                if c.is_ascii_alphabetic() {
                    final_byte = c;
                    break;
                }
                params.push(c);
            }
            if final_byte == 'H' {
                let nums: Vec<usize> = params.split(';').filter_map(|p| p.parse().ok()).collect();
                if nums.len() == 2 {
                    row = nums[0].saturating_sub(1);
                    col = nums[1].saturating_sub(1);
                }
            }
        }
    }
}

/// The final 24x32 cell grid the session emitted.
fn grid_of(bytes: &[u8]) -> Vec<String> {
    let mut grid = vec![vec![' '; 32]; 24];
    walk(bytes, &mut grid, &mut |_, _, _, _| {});
    grid.into_iter().map(|r| r.into_iter().collect()).collect()
}

/// Did any row of the screen ever read the needle?
fn ever_on_screen(bytes: &[u8], needle: &str) -> bool {
    let mut grid = vec![vec![' '; 32]; 24];
    let mut found = false;
    walk(bytes, &mut grid, &mut |g: &mut Vec<Vec<char>>, _, _, _| {
        if !found {
            found = g
                .iter()
                .any(|l| l.iter().collect::<String>().contains(needle));
        }
    });
    found
}

#[test]
fn spectrum_tty_literal_print_run_hello() {
    let dir = std::env::temp_dir().join("opencode-spectrum-tty-literal");
    std::fs::create_dir_all(&dir).unwrap();
    let cap = dir.join("capture.bin");
    // The item's play, literal: `10 PRINT "HELLO"` + ENTER, `RUN` + ENTER,
    // Ctrl-] quits — typed the way openloop play types it: the Enter is the
    // 0x0a byte (a Go-quoted `\n`), which crossterm in raw mode parses as
    // Ctrl+J, not KeyCode::Enter. The lane holds each chord ten frames with
    // ten frames of rest (sp02's proven cadence), so the sleeps give the
    // queue time to drain between sends.
    let script =
        "sleep 4\nsend 10 PRINT \"HELLO\"\\x0a\nsleep 12\nsend RUN\\x0a\nsleep 12\nsend \\x1d\n";
    let drive = Command::new("python3")
        .arg("../checks/pty_drive.py")
        .arg(&cap)
        .arg("60")
        .arg("--")
        .arg(env!("CARGO_BIN_EXE_i8080"))
        .arg("spectrum")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            use std::io::Write;
            child
                .stdin
                .as_mut()
                .unwrap()
                .write_all(script.as_bytes())
                .and_then(|_| child.wait_with_output())
        });
    let out = match drive {
        Ok(out) => out,
        Err(e) => panic!("could not drive the pty: {e}"),
    };
    assert_eq!(
        out.status.code(),
        Some(0),
        "the session must exit 0 on Ctrl-]; stderr: {}\nstdout: {}",
        String::from_utf8_lossy(&out.stderr),
        String::from_utf8_lossy(&out.stdout)
    );
    let bytes = std::fs::read(&cap).unwrap_or_default();
    assert!(
        ever_on_screen(&bytes, "Sinclair Research"),
        "the session never drew the boot copyright screen; capture: {} bytes",
        bytes.len()
    );
    // The GOAL outcome-1 verdict, read off the screen the session emitted.
    let grid = grid_of(&bytes);
    for want in ["HELLO", "0 OK, 10:1"] {
        assert!(
            grid.iter().any(|l| l.contains(want)),
            "the terminal screen has no '{want}' (the literal play); screen: {grid:?}"
        );
    }
    let stream = String::from_utf8_lossy(&bytes).into_owned();
    assert!(
        stream.contains("\x1b[?25h"),
        "the session did not show the cursor on quit; capture tail: {:?}",
        &stream[stream.len().saturating_sub(64)..]
    );
}
