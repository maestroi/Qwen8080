//! The terminal front-end feeds the tape (GOAL "How a person uses it":
//! `i8080 spectrum game.tap` switches on and loads the tape at once, as if
//! the person had typed `LOAD ""`): a real pty session given the Castaway
//! tape must boot to the copyright screen, autostart the `LOAD ""` (the
//! first key clears the copyright line, the editor shows the Load keyword),
//! and quit 0 on Ctrl-] — not refuse the file with `a tape needs --headless`
//! and exit 1 (the pre-fix behaviour this item fixes).
//!
//! Ground truth: the ROM's own copyright line and the editor's own keyword
//! echo, read out of the captured pty stream with the cursor walk
//! (spectrum_tty.rs's reader); driven through checks/pty_drive.py, never
//! hand-typed keys. Skips when the fixture is not fetched (LESSONS: tests
//! needing an unfetched fixture SKIP, not fail).

use std::process::Command;

/// Walk the emitted stream placing every character where the cursor stands
/// (the ANSI colours carry no text) into a 24x32 grid.
fn walk(bytes: &[u8], grid: &mut [Vec<char>]) {
    let s = String::from_utf8_lossy(bytes).into_owned();
    let mut row = 0usize;
    let mut col = 0usize;
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\x1b' {
            if row < 24 && col < 32 {
                grid[row][col] = c;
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

fn ever_on_screen(bytes: &[u8], needle: &str) -> bool {
    let mut grid = vec![vec![' '; 32]; 24];
    let mut found = false;
    let s = String::from_utf8_lossy(bytes).into_owned();
    let mut row = 0usize;
    let mut col = 0usize;
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\x1b' {
            if row < 24 && col < 32 {
                grid[row][col] = c;
                col += 1;
                if !found
                    && grid
                        .iter()
                        .any(|l| l.iter().collect::<String>().contains(needle))
                {
                    found = true;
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
    found
}

fn final_grid(bytes: &[u8]) -> Vec<String> {
    let mut grid = vec![vec![' '; 32]; 24];
    walk(bytes, &mut grid);
    grid.into_iter().map(|r| r.into_iter().collect()).collect()
}

#[test]
fn sp_tty_tape_loads_at_once() {
    let tap = std::path::Path::new("../fixtures/castaway/castaway/castawy.tap");
    if !tap.exists() {
        eprintln!("skip: fixtures/castaway/castaway/castawy.tap not fetched");
        return;
    }
    let dir = std::env::temp_dir().join("opencode-sp-tty-tape");
    std::fs::create_dir_all(&dir).unwrap();
    let cap = dir.join("capture.bin");
    // The \\x escape stays literal text (pty_drive.py's line.strip() eats a
    // real 0x1D). 12 s at the real 19.968 ms pace is ~600 frames: the boot
    // copyright, the autostarted `LOAD ""` (first key clears the line) and
    // the tape's leader/decode under way; then Ctrl-] quits.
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
    // The machine switched on: the ROM's own copyright line was drawn.
    assert!(
        ever_on_screen(&bytes, "Sinclair Research"),
        "the session never drew the boot copyright screen; capture: {} bytes",
        bytes.len()
    );
    // The autostart ran: the first key cleared the copyright line (GOAL: the
    // ROM leaves it up until the first key press), and the editor echoed the
    // LOAD keyword — the tape session is typing `LOAD ""` by itself (the
    // headless run at frame 250 shows `LOAD "L` mid-type; RUN's program CLS
    // clears the line again later, so the check is the history).
    let grid = final_grid(&bytes);
    assert!(
        !grid.iter().any(|l| l.contains("Sinclair Research")),
        "the copyright line survived to the end — no key was ever typed: {:?}",
        &grid[22..]
    );
    assert!(
        ever_on_screen(&bytes, "LOAD"),
        "the autostarted LOAD \"\" never reached the editor"
    );
}
