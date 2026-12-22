//! M10 integration test: the `games` list path hands back a clean list.
//!
//! QA's finding: Enter from the list plays the selected game and Esc returns
//! to the list loop, which redrew the list with NO screen clear — draw_list
//! writes only a few short rows, so every other row kept the stale game
//! frame's braille pixels. The bare `i8080` path used to open the list; it
//! now boots CP/M and the list lives behind `games`. This pins the list
//! path's contract at the byte level by driving the real binary in a pty
//! with the same checks/pty_drive.py the shell check uses: list → Enter →
//! coin → start → let frames flow → Esc (back to the list) → q. The capture
//! must show a full-screen clear AFTER the last braille pixel of the game and
//! BEFORE the list title is drawn again.

use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn games_enter_play_esc_hands_back_a_clean_list_not_the_stale_frame() {
    let manifest = env!("CARGO_MANIFEST_DIR");
    let driver = format!("{manifest}/../checks/pty_drive.py");
    let bin = env!("CARGO_BIN_EXE_i8080");
    let capture = format!(
        "/tmp/opencode/m10-list-return-capture.bin-{}",
        std::process::id()
    );
    // Open the `games` list, Enter to play, coin + start, let the game draw
    // for two seconds, Esc back to the list, q to quit. \xNN escapes are
    // decoded by pty_drive.py; \x0d is the Enter key in raw mode.
    let actions = "sleep 1.0\nsend \\x0d\nsleep 0.5\nsend C\nsleep 0.3\nsend 1\nsleep 2.5\nsend \\x1b\nsleep 0.8\nsend q\nsleep 0.3\n";
    let mut child = Command::new("python3")
        .arg(&driver)
        .arg(&capture)
        .arg("45")
        .arg("--")
        .arg(bin)
        .arg("games")
        .current_dir(format!("{manifest}/..")) // repo root: games/ resolves
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("failed to spawn the python3 pty driver");
    child
        .stdin
        .as_mut()
        .expect("piped stdin")
        .write_all(actions.as_bytes())
        .expect("write the pty actions");
    // Dropping stdin ends the action stream; pty_drive.py exits with the
    // child's status (0 = clean exit).
    let status = child.wait().expect("wait for the pty driver");
    assert!(status.success(), "the pty session ended badly: {status}");

    let cap = std::fs::read(capture).expect("the pty capture must exist");
    // The game really drew: braille pixels (U+2800..U+28FF = E2 A0..A3 ..).
    let last_braille = cap
        .windows(3)
        .rposition(|w| w[0] == 0xE2 && (0xA0..=0xA3).contains(&w[1]))
        .expect("the capture has no braille pixels — Enter never started the game");
    // The list title, exactly as draw_list writes it (it appears once at the
    // list's first draw and again after Esc; we care about the last).
    let title = "SPACE INVADERS — game list";
    let last_title = cap
        .windows(title.len())
        .rposition(|w| w == title.as_bytes())
        .expect("the capture lacks the game-list title");
    // A full-screen clear (\x1b[2J) after the last braille pixel and before
    // the list title is drawn again: the stale game frame must be gone before
    // the list is redrawn over it.
    let clear = b"\x1b[2J";
    let last_clear = cap
        .windows(clear.len())
        .rposition(|w| w == clear)
        .expect("the capture lacks a screen clear (\\x1b[2J)");
    assert!(
        last_clear > last_braille,
        "Esc handed back the stale game frame: the list was redrawn with no \
         screen clear after the last braille pixel (clear at {last_clear}, \
         last braille at {last_braille})"
    );
    assert!(
        last_title > last_clear,
        "the list title must be drawn after the screen clear (clear at \
         {last_clear}, title at {last_title})"
    );
}
