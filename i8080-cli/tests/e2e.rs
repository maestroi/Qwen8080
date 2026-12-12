//! End-to-end tests for the `i8080` binary: asm → cpm → play --headless.
//!
//! Expected bytes come from the documented 8080 encodings in the reference
//! material (8080a-table.html): MVI C,dd = 0E dd; LXI D,dddd = 11 dd dd;
//! CALL aaaa = CD dd dd; HLT = 76. ASCII: 'S'=53 'K'=4B 'E'=45 'L'=4C
//! 'T'=54 'O'=4F 'N'=4E '-'=2D CR=0D LF=0A '$'=24.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn i8080() -> Command {
    Command::new(env!("CARGO_BIN_EXE_i8080"))
}

fn tmp(name: &str) -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!("i8080-e2e-{}-{}", std::process::id(), name));
    p
}

/// The committed games/skeleton.asm program, as bytes (ORG 0100H):
/// prints "SKELETON-OK\r\n" via BDOS fn 9, then exits via BDOS fn 0.
fn skeleton_asm() -> String {
    "\
; games/skeleton.asm — thinnest end-to-end program.
        ORG     0100H
        MVI     C,009H        ; BDOS fn 9: print $-string at DE
        LXI     D,MSG
        CALL    0005H
        MVI     C,000H        ; BDOS fn 0: exit
        CALL    0005H
        HLT
MSG:    DB      'SKELETON-OK',0DH,0AH,'$'
"
    .to_string()
}

fn skeleton_bin() -> Vec<u8> {
    vec![
        0x0E, 0x09, // 0100 MVI C,09H
        0x11, 0x0E, 0x01, // 0102 LXI D,MSG (MSG = 010EH)
        0xCD, 0x05, 0x00, // 0105 CALL 0005H (BDOS)
        0x0E, 0x00, // 0108 MVI C,00H
        0xCD, 0x05, 0x00, // 010A CALL 0005H (BDOS)
        0x76, // 010D HLT
        // 010E MSG:
        0x53, 0x4B, 0x45, 0x4C, 0x45, 0x54, 0x4F, 0x4E, 0x2D, 0x4F, 0x4B, // SKELETON-OK
        0x0D, 0x0A, // CR LF
        0x24, // '$'
    ]
}

#[test]
fn asm_mode_writes_documented_bytes() {
    let src = tmp("skel.asm");
    let out = tmp("skel.bin");
    fs::write(&src, skeleton_asm()).unwrap();
    let status = i8080()
        .args(["asm", src.to_str().unwrap(), "-o", out.to_str().unwrap()])
        .status()
        .expect("run i8080 asm");
    assert!(status.success(), "asm mode must exit 0");
    let got = fs::read(&out).expect("read output bin");
    assert_eq!(got, skeleton_bin(), "assembled bytes must match the documented encodings");
    let _ = fs::remove_file(&src);
    let _ = fs::remove_file(&out);
}

#[test]
fn cpm_mode_runs_program_and_prints_its_text() {
    let bin = tmp("skel-cpm.bin");
    fs::write(&bin, skeleton_bin()).unwrap();
    let out = i8080()
        .args(["cpm", bin.to_str().unwrap()])
        .output()
        .expect("run i8080 cpm");
    assert!(out.status.success(), "cpm mode must exit 0");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("SKELETON-OK"),
        "BDOS fn 9 must print the string; got: {stdout:?}"
    );
    let _ = fs::remove_file(&bin);
}

#[test]
fn cpm_mode_missing_file_is_one_line_error_exit_1() {
    let out = i8080()
        .args(["cpm", "/nonexistent/no-such-file.bin"])
        .output()
        .expect("run i8080 cpm");
    assert!(!out.status.success(), "missing file must exit nonzero");
    assert_eq!(out.status.code(), Some(1), "missing file must exit 1");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("/nonexistent/no-such-file.bin"),
        "error must name the missing file: {err:?}"
    );
    assert!(err.lines().count() <= 2, "error must be one line: {err:?}");
}

#[test]
fn play_headless_writes_a_valid_png() {
    let bin = tmp("skel-play.bin");
    let png = tmp("skel-play.png");
    fs::write(&bin, skeleton_bin()).unwrap();
    let status = i8080()
        .args([
            "play",
            "--headless",
            "--frames",
            "1",
            "--screenshot",
            png.to_str().unwrap(),
            bin.to_str().unwrap(),
        ])
        .status()
        .expect("run i8080 play");
    assert!(status.success(), "play --headless must exit 0");
    let data = fs::read(&png).expect("read screenshot");
    // PNG signature, then IHDR with the documented screen size 224x256.
    assert_eq!(&data[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A], "PNG signature");
    assert_eq!(&data[12..16], b"IHDR", "first chunk must be IHDR");
    let w = u32::from_be_bytes(data[16..20].try_into().unwrap());
    let h = u32::from_be_bytes(data[20..24].try_into().unwrap());
    assert_eq!((w, h), (224, 256), "screen is 224 wide x 256 tall");
    assert!(data.ends_with(&[0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82]), "IEND chunk");
    let _ = fs::remove_file(&bin);
    let _ = fs::remove_file(&png);
}