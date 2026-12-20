//! The 100x40 score-visibility fix (PLAN M13 fix item): at a 100x40 terminal
//! no score or credit digits are visible anywhere — the picture's own HUD is
//! braille-drawn and scales down with the fit, so a person cannot tell whether
//! hits land. The fix draws the score (and credits) as ASCII inside the visible
//! area (the status line); this test drives the shipped binary at 100x40 the
//! way the item's check does (C coin, 1 start, capture ~2 s later) and
//! requires three consecutive ASCII digits on screen.
//!
//! Ground truth: the item's own check contract (`grep -Eq '[0-9]{3}'` on the
//! 100x40 capture) and the game's documented rules (score starts at 0000,
//! one credit after one coin — games/invaders.asm EQU table), not this
//! program's output.

use std::io::Write;
use std::process::Command;

#[test]
fn at_100x40_the_score_and_credits_are_ascii_visible_after_coin_and_start() {
    if Command::new("python3").arg("--version").output().is_err() {
        eprintln!("python3 not available — skipping the pty drive");
        return;
    }
    let rom = std::path::Path::new("../games/invaders.bin");
    assert!(rom.exists(), "games/invaders.bin must be built (M9)");
    let cap = format!("/tmp/opencode/score-status-e2e.txt-{}", std::process::id());
    // The item's check flow: launch at 100x40, coin, start, capture ~2 s in.
    let mut child = Command::new("python3")
        .args([
            "../checks/pty_drive.py",
            &cap,
            "10",
            "--",
            "sh",
            "-c",
            &format!(
                "stty rows 40 cols 100 2>/dev/null; exec {} play {}",
                env!("CARGO_BIN_EXE_i8080"),
                rom.display()
            ),
        ])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("python3 checks/pty_drive.py must run");
    child
        .stdin
        .as_mut()
        .expect("piped stdin")
        .write_all(b"sleep 1\nsend c\nsleep 0.3\nsend 1\nsleep 2\n")
        .expect("write the drive actions");
    drop(child.stdin.take());
    let status = child.wait().expect("wait for pty_drive");
    // rc 2 = the drive's timeout kill of the still-running game: expected.
    assert!(
        status.code().is_some_and(|c| c == 0 || c == 2),
        "pty_drive exited {:?}",
        status.code()
    );
    let data = std::fs::read(&cap).expect("the capture must exist");
    assert!(
        data.windows(15).any(|w| w == b"C coin  1 start".as_slice()),
        "the game screen must draw (the status line, not a crash)"
    );
    // The item's check greps a tmux *rendered* capture, so search the screen
    // text only: strip every escape sequence first (the raw pty stream carries
    // digits inside CSI parameters — `\x1b[?1049h` alone would pass vacuously).
    let mut text: Vec<u8> = Vec::with_capacity(data.len());
    let mut i = 0usize;
    while i < data.len() {
        if data[i] != 0x1b {
            text.push(data[i]);
            i += 1;
            continue;
        }
        // ESC: skip the whole sequence (CSI: params 0x30-0x3f, intermediates
        // 0x20-0x2f, final 0x40-0x7e; other escapes take one char).
        if i + 1 < data.len() && data[i + 1] == b'[' {
            i += 2;
            while i < data.len() && !(0x40..=0x7e).contains(&data[i]) {
                i += 1;
            }
            i += 1;
        } else {
            i += 2;
        }
    }
    let digits = text
        .windows(3)
        .any(|w| w[0].is_ascii_digit() && w[1].is_ascii_digit() && w[2].is_ascii_digit());
    assert!(
        digits,
        "no three consecutive ASCII digits on the 100x40 screen — the score \
         and credits are invisible, a person cannot tell whether hits land \
         (capture: {cap})"
    );
}
