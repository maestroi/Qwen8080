//! The `fix:` item "a small user source with ORG 0100H assembles, LOADs and
//! runs from the prompt". The filed check was unsatisfiable as written: its
//! keys had no Enter lines (commands concatenated, never ran), its `MVI E,O`
//! / `MVI E,K` used bare symbols DRI ASM rejects (value 0, prints NULs), and
//! it set `MVI C,02` once — BDOS's `mov c,e` (OS3BDOS.ASM bdose) clobbers C
//! with the output char, so the 2nd/3rd CALL ran with an invalid function
//! number and printed nothing. A valid source reloads C before every BDOS
//! call and uses CRLF line endings (LF-only hangs DRI ASM's scanner).
//!
//! This test pins the repaired play: ORG 0100H source -> ASM -> LOAD -> run
//! prints `OK`, with no `INVERTED LOAD ADDRESS` and a real (extractable)
//! UFIXL.COM — i.e. no phantom directory entry.

use std::path::PathBuf;
use std::process::Command;

fn i8080(args: &[&str], dir: &PathBuf) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_i8080"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("failed to run the i8080 binary");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("i8080-uxfixl-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn org_0100_source_assembles_loads_and_runs_printing_ok() {
    let dir = scratch("run");
    // CRLF source, C reloaded before each BDOS call, hex immediates.
    let src = "\tORG 0100H\r\n\tMVI C,02\r\n\tMVI E,4FH\r\n\tCALL 0005H\r\n\tMVI C,02\r\n\tMVI E,4BH\r\n\tCALL 0005H\r\n\tRET\r\n\tEND\r\n";
    let asm = dir.join("UFIXL.ASM");
    std::fs::write(&asm, src).unwrap();
    let img = dir.join("uxfixl.img");
    let _ = std::fs::remove_file(&img);

    let (rc, _o, err) = i8080(&["mkdisk", "--force", img.to_str().unwrap()], &dir);
    assert_eq!(rc, 0, "mkdisk failed: {err}");
    let (rc, _o, err) = i8080(
        &["disk", "put", img.to_str().unwrap(), asm.to_str().unwrap()],
        &dir,
    );
    assert_eq!(rc, 0, "disk put failed: {err}");

    // Enter (empty text line) terminates each command; without it the keys
    // concatenate and nothing runs.
    let keys = dir.join("keys.txt");
    std::fs::write(
        &keys,
        "100 ASM UFIXL\n100 \n100 LOAD UFIXL\n100 \n100 UFIXL\n100 \n",
    )
    .unwrap();
    let (rc, out, err) = i8080(
        &[
            "boot",
            "--headless",
            "--keys",
            keys.to_str().unwrap(),
            img.to_str().unwrap(),
        ],
        &dir,
    );
    assert_eq!(rc, 0, "headless run exited {rc}: {err}");
    assert!(out.contains("END OF ASSEMBLY"), "ASM did not finish: {out}");
    assert!(out.contains("OK"), "the program did not print OK: {out}");
    assert!(
        !out.contains("INVERTED"),
        "LOAD reported an inverted address: {out}"
    );

    // No phantom directory entry: the .COM LOAD produced is a real file the
    // host tool can extract (a phantom lists in DIR but is not in the image).
    let got = dir.join("ufixl-got.com");
    let (rc, _o, err) = i8080(
        &[
            "disk",
            "get",
            img.to_str().unwrap(),
            "UFIXL.COM",
            "-o",
            got.to_str().unwrap(),
        ],
        &dir,
    );
    assert_eq!(rc, 0, "disk get UFIXL.COM failed (phantom entry?): {err}");
    let bytes = std::fs::read(&got).unwrap();
    assert!(!bytes.is_empty(), "extracted UFIXL.COM is empty");
    // The run bytes must be the ORG 0100 program, record-padded.
    assert_eq!(bytes.len() % 128, 0, "not record-aligned: {}", bytes.len());
    assert_eq!(
        &bytes[..15],
        &[
            0x0e, 0x02, 0x1e, 0x4f, 0xcd, 0x05, 0x00, 0x0e, 0x02, 0x1e, 0x4b, 0xcd, 0x05, 0x00,
            0xc9
        ],
        "UFIXL.COM bytes differ from the assembled source"
    );
}
