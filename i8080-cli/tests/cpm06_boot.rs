//! M6 boot-level ground truth (ACCEPTANCE.md M6): at A>, `ASM DUMP` then
//! `LOAD DUMP` must leave a DUMP.COM on the image — the assembler's own
//! output — extractable with `disk get`. This is the scenario
//! `checks/cpm06.sh` gates; it is red on the BIOS checksum-vector overflow:
//! chksiz=16 needs a 16-byte check vector per drive, but chk00 reserved only
//! 4 bytes, so initialize's per-record checksum stores (read$dir tails into
//! `checksum` with C=true) spill 12 bytes into all00 and corrupt allocation
//! blocks 0-63. BDOS then hands the directory block to DUMP.PRN, the
//! directory is clobbered, and LOAD dies with "Bdos Err On A: R/O" without
//! ever creating DUMP.COM. Skipped when fixtures/cpm2-plm is not fetched.

use std::path::{Path, PathBuf};
use std::process::Command;

fn i8080(args: &[&str], dir: &Path) -> (i32, String, String) {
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
    let dir = std::env::temp_dir().join(format!("i8080-cpm06-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn load_dump_after_asm_dump_creates_dump_com_on_the_image() {
    let dir = scratch("boot");
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/cpm2-plm");
    let dump_asm = fixtures.join("DUMP.ASM");
    if !dump_asm.exists() {
        eprintln!("skip: fixtures/cpm2-plm not fetched (see checks/lib.sh fetch_zip)");
        return;
    }
    let img = dir.join("cpm06-boot.img");
    let _ = std::fs::remove_file(&img);
    let (rc, _o, err) = i8080(&["mkdisk", img.to_str().unwrap()], &dir);
    assert_eq!(rc, 0, "mkdisk failed: {err}");
    let (rc, _o, err) = i8080(
        &["disk", "put", img.to_str().unwrap(), "DUMP.ASM"],
        &fixtures,
    );
    assert_eq!(rc, 0, "disk put DUMP.ASM failed: {err}");

    // The gate's command sequence: assemble, load the output as a .COM,
    // then dump it (the third command also lets a broken boot still reach
    // the prompt, so the R/O assertion below pins the real symptom).
    let keys = dir.join("keys.txt");
    std::fs::write(
        &keys,
        "100 ASM DUMP\n100 \n100 LOAD DUMP\n100 \n100 DUMP DUMP.COM\n100 \n",
    )
    .unwrap();
    let (rc, out, err) = i8080(
        &[
            "boot",
            "--headless",
            "--keys",
            keys.to_str().unwrap(),
            "--until",
            "A>",
            img.to_str().unwrap(),
        ],
        &dir,
    );
    assert_eq!(rc, 0, "headless ASM/LOAD run exited {rc}: {err}");
    assert!(
        !out.contains("R/O"),
        "BDOS declared the disk read-only — the corrupt-allocation symptom: {out}"
    );

    // DUMP.COM must exist on the image, record-aligned, over the M2-ruled
    // 343-byte output, with the ruled 275-byte prefix identical to the
    // shipped DUMP.COM.
    let got = dir.join("dump-got.com");
    let (rc, _o, err) = i8080(
        &[
            "disk",
            "get",
            img.to_str().unwrap(),
            "DUMP.COM",
            "-o",
            got.to_str().unwrap(),
        ],
        &dir,
    );
    assert_eq!(
        rc, 0,
        "disk get DUMP.COM failed — LOAD never created it: {err}"
    );
    let bytes = std::fs::read(&got).unwrap();
    assert!(!bytes.is_empty(), "empty DUMP.COM");
    assert_eq!(bytes.len() % 128, 0, "not record-aligned: {}", bytes.len());
    assert!(
        bytes.len() >= 343,
        "shorter than the 343-byte output: {}",
        bytes.len()
    );
    let shipped = fixtures.join("DUMP.COM");
    if shipped.exists() {
        let s = std::fs::read(&shipped).unwrap();
        assert_eq!(
            &bytes[..275],
            &s[..275],
            "prefix differs from the shipped DUMP.COM (M2 ruled truth)"
        );
    }
}
