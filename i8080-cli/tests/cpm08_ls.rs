//! M8: `i8080 disk ls <img>` lists the files of a CP/M 2.2 image without
//! booting — the nine DRI tools on a fresh `mkdisk` image (GOAL.md's tool
//! list), the real directory of a 22srcimg.zip disk when the fixture is
//! present (expected set parsed independently from the reference image), and
//! a missing or invalid image as a one-line error, exit 1, never a panic.

use std::path::PathBuf;
use std::process::Command;

fn i8080(args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_i8080"))
        .args(args)
        .output()
        .expect("failed to run the i8080 binary");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn temp_image(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("cpm08-ls-{name}-{}.img", std::process::id()));
    let _ = std::fs::remove_file(&path);
    path
}

/// GOAL.md's nine Digital Research tools, the directory a fresh mkdisk
/// image carries (mkdisk.rs's TOOLS, in GOAL's order).
const NINE_TOOLS: [&str; 9] = [
    "PIP.COM",
    "ED.COM",
    "ASM.COM",
    "LOAD.COM",
    "STAT.COM",
    "DDT.COM",
    "DUMP.COM",
    "SUBMIT.COM",
    "XSUB.COM",
];

#[test]
fn ls_lists_the_nine_tools_on_a_fresh_image() {
    let img = temp_image("fresh");
    let (ok, _, err) = i8080(&["mkdisk", "--force", img.to_str().unwrap()]);
    assert!(ok, "mkdisk failed: {err}");
    let (ok, stdout, stderr) = i8080(&["disk", "ls", img.to_str().unwrap()]);
    let _ = std::fs::remove_file(&img);
    assert!(ok, "disk ls on a fresh image must exit 0, stderr: {stderr}");
    let mut lines: Vec<&str> = stdout
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    lines.sort();
    let mut expected = NINE_TOOLS.to_vec();
    expected.sort();
    assert_eq!(
        lines, expected,
        "disk ls must list exactly the nine tools, one per line: {stdout}"
    );
}

#[test]
fn ls_on_a_real_22srcimg_image_lists_its_directory() {
    // The real 22srcimg.zip disk (fetched by checks/cpm08.sh into the
    // gitignored fixtures/). Expected set: every non-0E5h directory entry's
    // NAME.TYPE, deduplicated — multi-extent files (OS3BDOS.ASM x5,
    // PIP.PLM x4 ...) are one file each, as CP/M's DIR shows them.
    let img = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fixtures/22srcimg/22src1.img");
    if !img.exists() {
        println!("22src1.img fixture absent — the cpm08.sh gate covers the real image");
        return;
    }
    let (ok, stdout, stderr) = i8080(&["disk", "ls", img.to_str().unwrap()]);
    assert!(
        ok,
        "disk ls on the real image must exit 0, stderr: {stderr}"
    );
    let mut lines: Vec<String> = stdout
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect();
    lines.sort();
    let expected = [
        "OS1BOOT.ASM",
        "OS2CCP.ASM",
        "OS3BDOS.ASM",
        "OS4BIOS.ASM",
        "OS5TRINT.SRC",
        "XSUB0.ASM",
        "XSUB1.ASM",
        "PIP.PLM",
        "PIP.LIN",
        "SUBMIT.PLM",
        "SUBMIT.LIN",
        "STAT.PLM",
        "STAT.LIN",
    ];
    let mut expected: Vec<String> = expected.iter().map(|s| s.to_string()).collect();
    expected.sort();
    assert_eq!(
        lines, expected,
        "disk ls must list the real disk's directory files: {stdout}"
    );
}

#[test]
fn ls_missing_image_is_one_line_error_exit_1() {
    let (ok, _stdout, stderr) = i8080(&["disk", "ls", "/nonexistent/cpm08-no-such.img"]);
    assert!(!ok, "disk ls on a missing image must exit non-zero");
    assert_eq!(stderr.lines().count(), 1, "exactly one line: {stderr}");
    assert!(
        !stderr.to_lowercase().contains("panic"),
        "never a panic: {stderr}"
    );
}

#[test]
fn ls_invalid_image_is_one_line_error_exit_1() {
    // A file that is not a 256,256-byte CP/M image: one line, exit 1.
    let img = temp_image("invalid");
    std::fs::write(&img, b"not a disk").unwrap();
    let (ok, _stdout, stderr) = i8080(&["disk", "ls", img.to_str().unwrap()]);
    let _ = std::fs::remove_file(&img);
    assert!(!ok, "disk ls on an invalid image must exit non-zero");
    assert_eq!(stderr.lines().count(), 1, "exactly one line: {stderr}");
    assert!(
        !stderr.to_lowercase().contains("panic"),
        "never a panic: {stderr}"
    );
}

#[test]
fn ls_without_an_image_is_one_line_error() {
    let (ok, _stdout, stderr) = i8080(&["disk", "ls"]);
    assert!(!ok, "disk ls with no image must exit non-zero");
    assert_eq!(stderr.lines().count(), 1, "exactly one line: {stderr}");
    assert!(
        !stderr.to_lowercase().contains("panic"),
        "never a panic: {stderr}"
    );
}
