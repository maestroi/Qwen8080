//! M5a-6: the HI-TECH compile chain completes and leaves `HELLO.COM` on the
//! 4 MB image. Two halves, both red on the old code:
//!
//! 1. `disk put` tail-fills the last record with 0x00, so CPP — which
//!    rand-writes its preprocessed image (`# 1 "HELLO.C"` + source, 53 B)
//!    and reads the record back — reads the 0x00 tail and `C HELLO.C` dies
//!    on `HELLO.C: 2: illegal character (00)` + budget exhaustion. Real CP/M
//!    files end their last record with 0x1A (the EOF character, ED's
//!    <ENDFILE> padding); the put must do the same.
//!
//! 2. End to end: a fresh `mkdisk --hd` image with the dist + `HELLO.C` put
//!    compiles `C HELLO.C` to completion (real banner, no "Not enough
//!    memory to run.", no "illegal character"), `HELLO` at `A>` prints
//!    `hello, world`, the session is back at `A>` (`--until 'A>'` only
//!    matches after the keys are exhausted) and `HELLO.COM` is left on the
//!    image for `disk get`.
//!
//! Ground truth: the item's own check (PLAN.md M5a-6) and GOAL outcome 5's
//! banner wording; the 0x1A convention is CP/M's own (ED pads <ENDFILE>,
//! `disk get` already strips a trailing 1Ah run from unpinned entries).

use std::path::{Path, PathBuf};
use std::process::Command;

fn i8080(args: &[&str]) -> (Option<i32>, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_i8080"))
        .args(args)
        .output()
        .expect("failed to run the i8080 binary");
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn tmp_dir(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("i8080-m5a6-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&path).expect("create temp dir");
    path
}

/// The last record of a 200-byte put must be tail-filled with 0x1A, not
/// 0x00: the image's raw bytes past the file's 200 data bytes (within the
/// 128-byte record) are read back by this test's own reader — the directory
/// entry, the double-mode word map and the linear block offset (HD block b
/// at byte 2048*b, first data block 16) — never `disk get` (which returns
/// the pinned length and would hide the tail).
#[test]
fn put_tail_fills_the_last_record_with_1a() {
    let d = tmp_dir("pad");
    let img = d.join("hd.img");
    std::fs::write(&img, i8080_cli::mkdisk::build_hd_image()).expect("write hd image");
    let src = d.join("TAIL.TXT");
    std::fs::write(&src, vec![b'A'; 200]).expect("write source");
    let (rc, _, err) = i8080(&["disk", "put", img.to_str().unwrap(), src.to_str().unwrap()]);
    assert_eq!(rc, Some(0), "disk put failed: {err}");

    let raw = std::fs::read(&img).expect("read image");
    // The entry the put wrote (byte 0 != 0E5, name+type match).
    let o = (0..1024)
        .find(|i| {
            raw[i * 32] != 0xE5
                && raw[i * 32 + 1..i * 32 + 9] == *b"TAIL    "
                && raw[i * 32 + 9..i * 32 + 12] == *b"TXT"
        })
        .expect("TAIL.TXT directory entry");
    assert_eq!(raw[o * 32 + 15], 2, "200 bytes = 2 records");
    // First map word = the file's first 2K block; data at 2048*b.
    let b = u16::from_le_bytes([raw[o * 32 + 16], raw[o * 32 + 17]]);
    let base = 2048 * b as usize;
    assert_eq!(&raw[base..base + 200], &[b'A'; 200], "the file's bytes");
    let tail = &raw[base + 200..base + 256];
    assert!(
        tail.iter().all(|&x| x == 0x1A),
        "the last record's tail must be 0x1A (CP/M's EOF character), got {:02X?} — a 0x00 tail is what CPP reads back and P1 rejects as an illegal character",
        &tail[..8]
    );
    std::fs::remove_dir_all(&d).ok();
}

/// The item's own end-to-end: fresh image, the whole dist + HELLO.C put,
/// `C HELLO.C` compiles to completion, `HELLO` prints `hello, world`, the
/// session returns to `A>`, and HELLO.COM lands on the image. Needs the
/// fetched dist (fixtures/hitech, as checks/lib.sh fetches it); skipped
/// when absent, like cpm05/06. Bounded by `timeout` so a runaway guest
/// fails the test instead of hanging the suite.
#[test]
fn c_hello_c_compiles_and_hello_runs_leaving_hello_com() {
    let dist = Path::new("../fixtures/hitech/HI-TECH-Z80-C-master/dist");
    if !dist.join("CPP.COM").exists() {
        eprintln!("skip: fixtures/hitech not fetched (see checks/lib.sh fetch_tar)");
        return;
    }
    let d = tmp_dir("e2e");
    for f in std::fs::read_dir(dist).expect("read dist") {
        let f = f.expect("dir entry");
        let name = f.file_name().to_string_lossy().into_owned();
        if name.ends_with(".COM")
            || name.ends_with(".OBJ")
            || name.ends_with(".LIB")
            || name.ends_with(".H")
            || name == "$EXEC.COM"
        {
            std::fs::copy(f.path(), d.join(&name)).expect("copy dist file");
        }
    }
    assert!(d.join("C309-22.COM").exists() && d.join("$EXEC.COM").exists());
    std::fs::rename(d.join("C309-22.COM"), d.join("C.COM")).expect("install C.COM");
    std::fs::write(
        d.join("HELLO.C"),
        "main() { printf(\"hello, world\\n\"); }\n",
    )
    .expect("write HELLO.C");

    let hd = d.join("hd.img");
    let (rc, _, err) = i8080(&["mkdisk", "--hd", hd.to_str().unwrap()]);
    assert_eq!(rc, Some(0), "mkdisk --hd: {err}");
    let mut put: Vec<String> = vec!["disk".into(), "put".into(), hd.to_str().unwrap().into()];
    for name in [
        "C.COM",
        "CPP.COM",
        "P1.COM",
        "CGEN.COM",
        "OPTIM.COM",
        "ZAS.COM",
        "LINQ.COM",
        "CRTCPM.OBJ",
        "LIBC.LIB",
        "$EXEC.COM",
    ] {
        put.push(d.join(name).to_str().unwrap().into());
    }
    let mut headers: Vec<PathBuf> = std::fs::read_dir(&d)
        .expect("read d")
        .map(|f| f.expect("dir entry").path())
        .filter(|p| p.extension().is_some_and(|e| e == "H"))
        .collect();
    headers.push(d.join("HELLO.C"));
    for p in &mut headers {
        put.push(p.to_str().unwrap().into());
    }
    let put: Vec<&str> = put.iter().map(String::as_str).collect();
    let (rc, _, err) = i8080(&put);
    assert_eq!(rc, Some(0), "disk put the compiler files: {err}");

    let keys = d.join("keys");
    std::fs::write(&keys, "100 C HELLO.C\n100 \n100 HELLO\n100 \n").expect("write keys");
    let run = Command::new("sh")
        .arg("-c")
        .arg("timeout 300 \"$@\"")
        .arg("sh")
        .arg(env!("CARGO_BIN_EXE_i8080"))
        .args([
            "boot",
            "--cpu",
            "z80",
            "--headless",
            "--keys",
            keys.to_str().unwrap(),
            "--until",
            "A>",
            hd.to_str().unwrap(),
        ])
        .output()
        .expect("run boot");
    let rc = run.status.code();
    let out = String::from_utf8_lossy(&run.stdout).into_owned();
    let err = String::from_utf8_lossy(&run.stderr).into_owned();
    assert_eq!(
        rc,
        Some(0),
        "boot exited {rc:?} — the session never returned to 'A>'?\nstdout:\n{out}\nstderr:\n{err}"
    );
    assert!(
        out.contains("Hi-Tech Z80 C Compiler (CP/M-80) V3.09-22"),
        "no real compiler sign-on (GOAL outcome 5's wording):\n{out}"
    );
    assert!(
        !out.contains("Not enough memory"),
        "the chain hit the CRT's memmes path:\n{out}"
    );
    assert!(
        !out.contains("illegal character"),
        "a pass rejected a byte CPP wrote:\n{out}"
    );
    assert!(out.contains("hello, world"), "HELLO did not print:\n{out}");

    let got = d.join("HELLO.COM");
    let (rc, _, err) = i8080(&[
        "disk",
        "get",
        hd.to_str().unwrap(),
        "HELLO.COM",
        "-o",
        got.to_str().unwrap(),
    ]);
    assert_eq!(rc, Some(0), "disk get HELLO.COM: {err}");
    let com = std::fs::read(&got).expect("read HELLO.COM");
    assert!(!com.is_empty(), "HELLO.COM is empty");
    std::fs::remove_dir_all(&d).ok();
}
