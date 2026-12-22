//! M1 — the machine switches on: `i8080 spectrum --headless --frames N
//! --screenshot out.png` boots the embedded 48K ROM and writes the picture.
//! This test drives the real product binary and pins the PNG's structure
//! (magic, IHDR geometry, RGB colour type); the pixels themselves are read
//! back by the check side (checks/png.py + checks/text.py), never by this
//! project's code.

use std::process::Command;

#[test]
fn spectrum_headless_writes_a_352x288_rgb_png() {
    let out = std::env::temp_dir().join(format!(
        "i8080-spectrum-boot-test.png-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&out);
    let status = Command::new(env!("CARGO_BIN_EXE_i8080"))
        .args(["spectrum", "--headless", "--frames", "100", "--screenshot"])
        .arg(&out)
        .output()
        .expect("run the binary");
    assert!(
        status.status.success(),
        "`i8080 spectrum --headless` exited with {:?}: {}",
        status.status.code(),
        String::from_utf8_lossy(&status.stderr)
    );
    let data = std::fs::read(&out).expect("the screenshot was written");
    assert_eq!(&data[0..8], b"\x89PNG\r\n\x1a\n", "not a PNG");
    // IHDR: the 256x192 screen with the 48px border (48K reference: "the
    // border is 48 pixels wide at each side") = 352x288, 8-bit RGB.
    assert_eq!(&data[16..20], &352u32.to_be_bytes(), "PNG width");
    assert_eq!(&data[20..24], &288u32.to_be_bytes(), "PNG height");
    assert_eq!(data[24], 8, "PNG bit depth");
    assert_eq!(data[25], 2, "PNG colour type (RGB)");
    let _ = std::fs::remove_file(&out);
}
