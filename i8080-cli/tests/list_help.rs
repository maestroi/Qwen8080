//! M10 fix: the game list teaches how to play (GOAL.md "a title and one line
//! on how to play").
//!
//! The list's only help line was navigation ("↑/↓ choose   Enter play   Esc or
//! q quit"), so a first-time user who never enters the game was not told the
//! game keys until they played or read --help. The list must carry the same
//! game-keys line GOAL.md documents for the in-game status line (`C coin  1
//! start  ←/→ or A/D move  Space fire  P pause  Esc back/quit`), so both
//! screens teach the same keys and the list line matches the status line.

use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn the_game_list_carries_the_game_keys_line() {
    let manifest = env!("CARGO_MANIFEST_DIR");
    let driver = format!("{manifest}/../checks/pty_drive.py");
    let bin = env!("CARGO_BIN_EXE_i8080");
    let capture = format!("/tmp/opencode/list-help-capture.bin-{}", std::process::id());
    // `i8080 games` opens the full-screen list; let it draw, then q quits (rc 0).
    let actions = "sleep 1.0\nsend q\nsleep 0.3\n";
    let mut child = Command::new("python3")
        .arg(&driver)
        .arg(&capture)
        .arg("10")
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
    // The list really drew: title and navigation line.
    let title = "SPACE INVADERS — game list";
    assert!(
        cap.windows(title.len()).any(|w| w == title.as_bytes()),
        "the capture lacks the game-list title"
    );
    let nav = "↑/↓ choose   Enter play   Esc or q quit";
    assert!(
        cap.windows(nav.len()).any(|w| w == nav.as_bytes()),
        "the capture lacks the navigation help line"
    );
    // The fix: the game keys, exactly the GOAL.md-documented status-line
    // keys, so the list line matches the in-game status line.
    let keys = "C coin  1 start  ←/→ or A/D move  Space fire  P pause  Esc back/quit";
    assert!(
        cap.windows(keys.len()).any(|w| w == keys.as_bytes()),
        "the list never tells the player the game keys (no game-keys line)"
    );
}
