//! fix: the boot console owns the screen. On entry the terminal is cleared
//! and the cursor homed, so the sign-on starts at row 1 with no old text
//! above it; Ctrl-] still quits cleanly (exit 0).
//!
//! Ground truth, not self-golden: the exact ANSI control bytes are the
//! documented ones — ESC [ 2 J clears the screen, ESC [ H homes the cursor —
//! and the sign-on text is the one the PLAN check greps (`64K CP/M`). The
//! run is a real pty session (`script` allocates one, so crossterm's raw
//! mode works and the escape bytes land in the capture); on the old code the
//! session stream starts with the sign-on itself and this test fails.
//! `script` buffers its typescript until the child exits, so the quit key
//! goes on a fixed delay (the sign-on is written milliseconds after start)
//! and the header line it prepends is stripped before comparing.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const SIGNON: &[u8] = b"64K CP/M";
/// ANSI clear-screen + home-cursor, the documented bytes the fix must emit.
const CLEAR_HOME: &[u8] = b"\x1b[2J\x1b[H";

fn scratch() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "i8080-fixscreen-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

#[test]
fn boot_clears_and_homes_before_the_signon() {
    let dir = scratch();
    let img = dir.join("fixscreen.img");
    i8080_cli::mkdisk::mkdisk_file(&img, true).expect("mkdisk");
    let cap = dir.join("capture.bin");

    // `script -q -e -c CMD file` runs CMD on a fresh pty and records the raw
    // byte stream to `cap`; -e propagates the child's exit code.
    let cmd = format!("{} boot {}", env!("CARGO_BIN_EXE_i8080"), img.display());
    let mut child = Command::new("script")
        .args(["-q", "-e", "-c", &cmd, cap.to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("failed to start script(1)");

    // The sign-on is written right after raw mode (no guest work in between),
    // so a fixed delay is safe; Ctrl-] quits from anywhere, mid-boot or at
    // the prompt.
    std::thread::sleep(Duration::from_secs(5));
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(&[0x1d])
        .expect("send Ctrl-]");

    let deadline = Instant::now() + Duration::from_secs(30);
    let status = loop {
        if let Some(s) = child.try_wait().expect("wait") {
            break s;
        }
        assert!(
            Instant::now() < deadline,
            "the session did not quit on Ctrl-]"
        );
        std::thread::sleep(Duration::from_millis(50));
    };
    assert!(
        status.success(),
        "boot exited with {:?}, expected 0 after Ctrl-]",
        status.code()
    );

    let cap = std::fs::read(&cap).expect("read capture");
    // Strip script(1)'s one-line "Script started ..." header.
    let stream = &cap[cap
        .iter()
        .position(|&b| b == b'\n')
        .map(|i| i + 1)
        .unwrap_or(0)..];
    assert!(
        stream.starts_with(CLEAR_HOME),
        "the session screen does not start with clear+home (ESC[2J ESC[H): {:?}",
        String::from_utf8_lossy(&stream[..stream.len().min(24)])
    );
    assert!(
        contains(stream, SIGNON),
        "the sign-on never appeared after clear+home"
    );
}
