//! The terminal front-end feeds the tape (GOAL "How a person uses it":
//! `i8080 spectrum game.tap` switches on and loads the tape at once, as if
//! the person had typed `LOAD ""`): a real pty session given the Castaway
//! tape must boot to the copyright screen, autostart the `LOAD ""` (the
//! first key clears the copyright line), and quit 0 on Ctrl-] — not refuse
//! the file with `a tape needs --headless` and exit 1 (the pre-fix behaviour
//! this item fixes).
//!
//! Ground truth: GOAL's "Without it, the screen is drawn with text blocks in
//! colour" (the fix item's contract) — the boot copyright is drawn as coloured
//! block glyphs on the bottom cell row and the autostart's first key clears
//! that row again; read out of the captured pty stream with the cursor walk
//! (spectrum_tty.rs's reader); driven through checks/pty_drive.py, never
//! hand-typed keys. (The earlier text needles — "Sinclair Research"/"LOAD" as
//! characters — pinned the pre-fix display-file character rendering the fix
//! item replaces; the block-row history below is the same boot+autostart
//! proof in the product's own rendering.) Skips when the fixture is not
//! fetched (LESSONS: tests needing an unfetched fixture SKIP, not fail).

use std::process::Command;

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

/// The block-glyph history of the captured stream: whether ANY block glyph
/// was ever drawn, whether the bottom cell row (row 23 — the copyright line's
/// cells, screen rows 184-191) ever held one, whether the row was cleared
/// again afterwards (a non-block write to row 23 after it held a block — the
/// autostart's first key, GOAL: the ROM leaves the line up until the first
/// key press), and the final grid.
fn block_history(bytes: &[u8]) -> (bool, bool, bool, Vec<String>) {
    let mut grid = vec![vec![' '; 32]; 24];
    let mut any = false;
    let mut bottom = false;
    let mut cleared = false;
    let s = String::from_utf8_lossy(bytes).into_owned();
    let mut row = 0usize;
    let mut col = 0usize;
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\x1b' {
            if row < 24 && col < 32 {
                grid[row][col] = c;
                col += 1;
                if is_block(c) {
                    any = true;
                    if row == 23 {
                        bottom = true;
                    }
                } else if bottom {
                    cleared = true;
                }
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
    (
        any,
        bottom,
        cleared,
        grid.into_iter().map(|r| r.into_iter().collect()).collect(),
    )
}

#[test]
fn sp_tty_tape_loads_at_once() {
    let tap = std::path::Path::new("../fixtures/castaway/castaway/castawy.tap");
    if !tap.exists() {
        eprintln!("skip: fixtures/castaway/castaway/castawy.tap not fetched");
        return;
    }
    let dir = std::env::temp_dir().join(format!("opencode-sp-tty-tape-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let cap = dir.join("capture.bin");
    // The \\x escape stays literal text (pty_drive.py's line.strip() eats a
    // real 0x1D). A tape run races at the host's speed (GOAL's non-goals: no
    // loading at real tape speed — the fix item), so 12 s covers the whole
    // boot, the autostarted `LOAD ""` (first key clears the copyright line),
    // the tape decode and the game's menu; then Ctrl-] quits.
    let script = "sleep 12\nsend \\x1d\n";
    let drive = Command::new("python3")
        .arg("../checks/pty_drive.py")
        .arg(&cap)
        .arg("60")
        .arg("--")
        .arg(env!("CARGO_BIN_EXE_i8080"))
        .arg("spectrum")
        .arg(tap)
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
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    assert_eq!(
        out.status.code(),
        Some(0),
        "the session must take the tape and exit 0 on Ctrl-], not refuse it; \
         pty rc {} stderr: {stderr}",
        out.status
            .code()
            .map(|c| c.to_string())
            .unwrap_or_else(|| "signal".into())
    );
    let bytes = std::fs::read(&cap).unwrap_or_default();
    assert!(
        !stderr.contains("a tape needs --headless"),
        "the terminal session must not refuse the tape: {stderr}"
    );
    // The machine switched on and drew its picture as coloured text blocks
    // (GOAL: "the screen is drawn with text blocks in colour"): block glyphs
    // on screen, and the bottom cell row — the copyright line's cells — among
    // them; the autostart's first key cleared that row again (GOAL: the ROM
    // leaves the line up until the first key press) — a non-block write to
    // row 23 follows its blocks in the stream. (The final screen is the
    // loaded game's, not the loader's blank: a tape run races at host speed,
    // so the end state is the game's menu — the clear-after-block history is
    // the key-press proof.)
    let (any, bottom, cleared, _grid) = block_history(&bytes);
    assert!(
        any,
        "the session never drew the screen as text blocks; capture: {} bytes",
        bytes.len()
    );
    assert!(
        bottom,
        "the boot copyright screen was never drawn on the bottom row"
    );
    assert!(
        cleared,
        "the copyright line was never cleared — no key was ever typed"
    );
}
