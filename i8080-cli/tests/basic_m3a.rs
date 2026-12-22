//! M3a ground truth: `i8080 basic work.img` (an `i8080 mkdisk` image) starts
//! BBC BASIC on that disk with no warning line; the FOR/PRINT/NEXT program,
//! `SAVE "SQUARES"`, `BYE` write the image and exit 0; `i8080 disk ls` lists
//! `SQUARES.BBC` — the .BBC auto-extension is BBC BASIC's own default-save
//! behaviour (GOAL outcome 3 / the BBC manual), and the listing is read back
//! from the image the guest wrote, never from this session's console.
//!
//! The keys are PLAN M3a's own (bare `BYE` answers "Mistake" in the unmodified
//! COM and the session ends on the idle rule at the exhausted-keys prompt).
//!
//! The red this test proves: a machine entered directly at the program skips
//! the BIOS cold start and the CCP, so BDOS's per-disk state (the DPB copy
//! `sectpt` included, filled by the CCP init's fn-13 `select`) stays zero —
//! `seek`'s track loop (OS3BDOS.ASM's seek1) then adds a zero stride forever
//! and BBC BASIC's SAVE spins to the instruction budget. The bounded run
//! below fails on that spin (timeout kill / non-zero exit) and passes once
//! the machine runs the same fn-13 init the CCP runs.

use std::path::PathBuf;
use std::process::Command;

fn i8080(args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_i8080"))
        .args(args)
        .output()
        .expect("failed to run the i8080 binary");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn basic_with_image_saves_square_bbc() {
    let d = scratch("m3a-basic-test");
    let img = d.join("work.img");
    let s = img.to_str().unwrap();
    let (rc, _, err) = i8080(&["mkdisk", "--force", s]);
    assert_eq!(rc, 0, "mkdisk {s}: {err}");

    let keys = d.join("keys");
    std::fs::write(
        &keys,
        "100 10 FOR I=1 TO 3\n100 \n100 20 PRINT I*I\n100 \n100 30 NEXT\n100 \n100 RUN\n100 \n100 SAVE \"SQUARES\"\n100 \n100 BYE\n100 \n",
    )
    .unwrap();

    // Bounded: on uninitialized BDOS disk state the guest spins in `seek` to
    // the instruction budget — the timeout kill is the red, not a hang.
    let out = Command::new("timeout")
        .args([
            "240",
            env!("CARGO_BIN_EXE_i8080"),
            "basic",
            "--headless",
            "--keys",
            keys.to_str().unwrap(),
            s,
        ])
        .output()
        .expect("failed to run the bounded basic");
    let rc = out.status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    assert_eq!(
        rc, 0,
        "basic with an image exited {rc} (want 0; a spin to the budget is the \
         uninitialized-disk red): {stderr}"
    );
    assert!(
        stdout.contains("BBC BASIC (Z80) Version 5.00"),
        "no sign-on with an image (GOAL outcome 3): {stdout}"
    );
    // No warning line: an image is present, saved programs are not lost
    // (the lost-saves warning is the no-image machine's, M3).
    assert!(
        !stdout.to_ascii_lowercase().contains("lost"),
        "a warning line appeared with an image (GOAL outcome 3): {stdout}"
    );
    // RUN of the typed program printed its three lines before the SAVE
    // (BBC right-aligns printed numbers, so trim both ends).
    for v in ["1", "4", "9"] {
        assert!(
            stdout.lines().any(|l| l.trim() == v),
            "RUN printed no line '{v}' (the program never ran): {stdout}"
        );
    }

    // The image the guest wrote lists SQUARES.BBC — read back from the file,
    // not from the session.
    let (rc, lsout, err) = i8080(&["disk", "ls", s]);
    assert_eq!(rc, 0, "disk ls {s}: {err}");
    assert!(
        lsout.lines().any(|l| l.trim() == "SQUARES.BBC"),
        "disk ls does not list SQUARES.BBC (the .BBC auto-extension, \
         GOAL outcome 3): {lsout}"
    );
}
