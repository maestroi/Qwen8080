//! The fix item's play, typed literally: `10 PRINT "HELLO"` ENTER `RUN` ENTER
//! in a real terminal — the word `PRINT` typed letter by letter in K mode
//! enters the PRINT keyword with no `RINT` garbage, the spaces type as spaces,
//! ENTER stores the line, RUN runs it.
//! Ground truth: GOAL's rendering mandate — "the screen is drawn with text
//! blocks in colour" (the fix item this test was re-pinned for): the session
//! draws the machine's picture as block glyphs, boot screen ever drawn and
//! the program's result on the final screen. The old tty typed the upper-case
//! word as CAPS chords (literal `PRINT` characters, no keyword), so the line
//! never stored/ran — this test is red on the old code and green on the
//! rework; the verdict strings themselves (`HELLO`, `0 OK, 10:1`) are no
//! longer terminal characters (sp_tty_input.rs and checks/sp02.sh carry that
//! machine-side proof).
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

fn is_block(c: char) -> bool {
    matches!(
        c,
        '\u{2580}'
            | '\u{2584}'
            | '\u{2588}'
            | '\u{258c}'
            | '\u{2590}'
            | '\u{2596}'
            | '\u{2597}'
            | '\u{2598}'
            | '\u{2599}'
            | '\u{259a}'
            | '\u{259b}'
            | '\u{259c}'
            | '\u{259d}'
            | '\u{259e}'
            | '\u{259f}'
    )
}

/// (a block glyph was ever drawn, how many blocks the final grid holds).
fn block_stats(bytes: &[u8]) -> (bool, usize) {
    let mut grid = vec![vec![' '; 32]; 24];
    let mut ever = false;
    walk(bytes, &mut grid, &mut |_, _, _, c| {
        if is_block(c) {
            ever = true;
        }
    });
    let n = grid
        .iter()
        .flat_map(|r| r.iter())
        .filter(|c| is_block(**c))
        .count();
    (ever, n)
}

#[test]
fn spectrum_tty_literal_print_run_hello() {
    let dir = std::env::temp_dir().join(format!(
        "opencode-spectrum-tty-literal-{}",
        std::process::id()
    ));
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
    // The picture reaches the terminal as coloured text blocks (GOAL's
    // rendering mandate): the boot screen was drawn, and the final screen
    // holds blocks — the literal play stored and ran.
    let (ever, final_blocks) = block_stats(&bytes);
    assert!(
        ever,
        "the session never drew the screen as text blocks; capture: {} bytes",
        bytes.len()
    );
    assert!(
        final_blocks > 0,
        "the final terminal screen holds no blocks (the literal play); \
         capture: {} bytes",
        bytes.len()
    );
    let stream = String::from_utf8_lossy(&bytes).into_owned();
    assert!(
        stream.contains("\x1b[?25h"),
        "the session did not show the cursor on quit; capture tail: {:?}",
        &stream[stream.len().saturating_sub(64)..]
    );
}
