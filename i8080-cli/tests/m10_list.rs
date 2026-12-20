//! M10 integration test: the game→list handoff shows a clean list.
//!
//! QA's finding: Esc from the game drew the list OVER the stale game frame —
//! draw_list writes only a few short rows, so every other row kept the old
//! picture's braille pixels and the status line. The real check is the [ux]
//! play in a terminal; this pins the contract at the byte level by driving
//! the real binary in a pty with the same checks/pty_drive.py the shell
//! check uses: start a game, let frames flow, press Esc (back to the list),
//! then q. The capture must show a full-screen clear AFTER the last braille
//! pixel of the game and BEFORE the list title — a clean list, not the list
//! drawn over the stale frame.

use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn esc_from_the_game_hands_back_a_clean_list_not_the_stale_frame() {
    let manifest = env!("CARGO_MANIFEST_DIR");
    let driver = format!("{manifest}/../checks/pty_drive.py");
    let bin = env!("CARGO_BIN_EXE_i8080");
    let capture = format!("/tmp/opencode/m10-list-capture.bin-{}", std::process::id());
    // Boot, coin, start, let the game draw for two seconds, Esc to the list,
    // q to quit. \xNN escapes are decoded by pty_drive.py.
    let actions = "sleep 1.0\nsend C\nsleep 0.3\nsend 1\nsleep 2.0\nsend \\x1b\nsleep 0.8\nsend q\nsleep 0.3\n";
    let mut child = Command::new("python3")
        .arg(&driver)
        .arg(&capture)
        .arg("45")
        .arg("--")
        .arg(bin)
        .arg("play")
        .arg("games/invaders.bin")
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
    // The game really drew: braille pixels (U+2800..U+28FF = E2 A0..A3 ..)
    // and the status line must be in the capture.
    let last_braille = cap
        .windows(3)
        .rposition(|w| w[0] == 0xE2 && (0xA0..=0xA3).contains(&w[1]))
        .expect("the capture has no braille pixels — the game never drew a frame");
    assert!(
        cap.windows(6).any(|w| w == b"C coin"),
        "the capture lacks the status line"
    );
    // The list title, exactly as draw_list writes it.
    let title = "SPACE INVADERS — game list";
    let idx_title = cap
        .windows(title.len())
        .position(|w| w == title.as_bytes())
        .expect("the capture lacks the game-list title");
    // A full-screen clear (\x1b[2J) after the last braille pixel and before
    // the title: the stale game frame must be gone before the list is drawn.
    let clear = b"\x1b[2J";
    let idx_clear = cap
        .windows(clear.len())
        .rposition(|w| w == clear)
        .expect("the capture lacks a screen clear (\\x1b[2J)");
    assert!(
        idx_clear > last_braille,
        "Esc handed back the stale game frame: the list was drawn with no \
         screen clear after the last braille pixel (clear at {idx_clear}, \
         last braille at {last_braille})"
    );
    assert!(
        idx_clear < idx_title,
        "the screen clear must come before the list title (clear at \
         {idx_clear}, title at {idx_title})"
    );
}
