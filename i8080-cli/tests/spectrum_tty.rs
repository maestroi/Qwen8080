//! M2 the interactive session: `i8080 spectrum` in a real terminal (raw mode,
//! coloured text, Ctrl-]) takes the typed keys through to the ROM and reaches
//! GOAL outcome 1's verdict. The way this machine takes the program (sp02's
//! proven probes out of the committed ROM): `10p` stores `10 PRINT` (p in K
//! mode expands to PRINT), `"` is SYMBOL SHIFT+P, `HELLO` is CAPS SHIFT chords
//! (the string content, upper-case as typed), ENTER stores, plain `r` + ENTER
//! runs it (printing `HELLO` and the report `0 OK, ...`), plain `k` + ENTER
//! lists (the echo `10 PRINT  "HELLO"`). Ctrl-] quits and leaves the terminal
//! as it was (the cursor is shown again; raw mode is off — the pty capture is
//! the evidence).
//!
//! Ground truth: the verdict strings are GOAL.md outcome 1's, read back out of
//! the captured pty stream with the ANSI escapes stripped (the stream is the
//! product's own picture, so the assertion is the GOAL wording, not a golden
//! of this program). Driven through checks/pty_drive.py (the repo's pty
//! driver, the same one the sp07 quit clause uses), never hand-typed keys.

use std::process::Command;

/// Walk the emitted stream placing every character where the cursor stands
/// (the ANSI colours carry no text) into `grid`, calling `hit` per placement.
/// The stripped stream would interleave emissions from different frames and
/// misread the screen; the grid is what the person sees.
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

/// Did any row of the screen ever read the needle? (The walk places every
/// emitted character where the cursor stands, so a transient screen counts —
/// the boot copyright is overwritten by typing, established M2a behaviour.)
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
fn spectrum_tty_types_runs_and_lists_hello() {
    let dir = std::env::temp_dir().join("opencode-spectrum-tty");
    std::fs::create_dir_all(&dir).unwrap();
    let cap = dir.join("capture.bin");
    // The \\x escapes must stay literal text: pty_drive.py's line.strip()
    // eats a real trailing GS byte (0x1D is Python whitespace) — the
    // bare_boot rule. The script is the fix item's play, typed the way the
    // machine takes it (sp02's keys-main cadence: the lane holds each chord
    // ten frames with ten frames of rest — the headless keys file's proven
    // spacing): `10p "HELLO"` ENTER (store), `r` ENTER (run), `k` ENTER
    // (list), then Ctrl-] quits.
    let script = "sleep 4\nsend 10p \"HELLO\"\nsleep 6\nsend \\x0d\nsleep 2\nsend r\nsleep 2\nsend \\x0d\nsleep 3\nsend k\nsleep 2\nsend \\x0d\nsleep 3\nsend \\x1d\n";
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
    // The boot copyright screen (GOAL outcome 1's first picture): drawn before
    // any key is typed, then overwritten by the edit line.
    assert!(
        ever_on_screen(&bytes, "Sinclair Research"),
        "the session never drew the boot copyright screen; capture: {} bytes",
        bytes.len()
    );
    // The GOAL verdict, read off the final screen the session emitted.
    let grid = grid_of(&bytes);
    for want in ["HELLO", "10 PRINT", "0 OK"] {
        assert!(
            grid.iter().any(|l| l.contains(want)),
            "the terminal screen has no '{want}' (GOAL outcome 1); screen: {grid:?}"
        );
    }
    // Ctrl-] left the terminal as it was: the session ends by showing the
    // cursor again (crossterm's Show, the visible half of the restore).
    let stream = String::from_utf8_lossy(&bytes).into_owned();
    assert!(
        stream.contains("\x1b[?25h"),
        "the session did not show the cursor on quit; capture tail: {:?}",
        &stream[stream.len().saturating_sub(64)..]
    );
}
