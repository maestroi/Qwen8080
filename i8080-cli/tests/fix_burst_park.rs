//! fix: a burst of keys typed at the idle `A>` prompt must run as one whole
//! command. The defect: the tty run loop drained every key that had arrived
//! into the bus while the guest sat blocked, then — `blocked` still raised —
//! parked on the next key's blocking read instead of letting the guest run;
//! the buffered keys stayed unconsumed until the next key arrived, so one
//! burst echoed only its first character (`A>D`) and the command never ran.
//!
//! Ground truth, not self-golden: `A: PIP      COM :` is GOAL outcome 3's
//! documented DIR listing (the real CCP's format, the same string the cpm04
//! gate asserts); on the old code the session freezes at `A>D` and this test
//! fails. The run is a real pty session (`script` allocates one, so crossterm's
//! raw mode works); `script` buffers the capture until the child exits, so
//! the quit key goes on a fixed delay.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// GOAL outcome 3's DIR listing, the real CCP's own format.
const DIR_LISTING: &[u8] = b"A: PIP      COM :";

fn scratch() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "i8080-burstpark-{}-{}",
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
fn a_key_burst_at_the_prompt_runs_as_one_command() {
    let dir = scratch();
    let img = dir.join("burstpark.img");
    i8080_cli::mkdisk::mkdisk_file(&img, true).expect("mkdisk");
    let cap = dir.join("capture.bin");

    let cmd = format!("{} boot {}", env!("CARGO_BIN_EXE_i8080"), img.display());
    let mut child = Command::new("script")
        .args(["-q", "-e", "-c", &cmd, cap.to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("failed to start script(1)");

    // Boot, reach the `A>` prompt and let the guest settle into its idle
    // blocked wait; then one burst: the whole DIR command plus its Enter.
    std::thread::sleep(Duration::from_secs(5));
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(b"DIR\r")
        .expect("send DIR burst");
    // The listing must be on screen well inside this window (the headless
    // run prints it in milliseconds); then quit.
    std::thread::sleep(Duration::from_secs(4));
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
        contains(stream, DIR_LISTING),
        "the DIR burst never ran as one command (the guest froze on its own \
         buffered keys): {:?}",
        String::from_utf8_lossy(&stream[stream.len().min(64)..])
    );
}
