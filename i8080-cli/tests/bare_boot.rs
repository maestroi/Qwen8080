//! The bare `i8080` path (and `i8080 --cpu z80`) is CP/M at once: the
//! sign-on and `A>` appear, DIR lists the tools, Ctrl-] quits clean — pinned
//! at the byte level in a pty with checks/pty_drive.py, in a temporary cwd
//! so the cpm.img the first run creates lands there, not in the repo. The
//! unknown-`--cpu` error contract is pinned without a terminal.

use std::io::Write;
use std::process::{Command, Stdio};

/// One bare pty session: `cpu_args` (e.g. `["--cpu", "z80"]`) before the
/// (implicit) cpm.img, DIR, then Ctrl-]. Asserts the sign-on, the prompt, a
/// DIR listing and a clean Ctrl-] exit; returns the workdir.
fn bare_session(name: &str, cpu_args: &[&str]) -> std::path::PathBuf {
    let manifest = env!("CARGO_MANIFEST_DIR");
    let driver = format!("{manifest}/../checks/pty_drive.py");
    let bin = env!("CARGO_BIN_EXE_i8080");
    let dir = std::env::temp_dir().join(format!("bare_boot_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create workdir");
    let capture = dir.join("capture.bin");
    // Cold boot (generous: the test binary is a debug build), DIR, Ctrl-].
    // The \\x escapes must stay literal text: pty_drive.py decodes them and
    // its line.strip() would eat a real trailing CR/GS byte.
    let actions = "sleep 5.0\nsend DIR\\x0d\nsleep 5.0\nsend \\x1d\nsleep 1.0\n";
    let mut cmd = Command::new("python3");
    cmd.arg(&driver).arg(&capture).arg("60").arg("--").arg(bin);
    for a in cpu_args {
        cmd.arg(a);
    }
    let mut child = cmd
        .current_dir(&dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("failed to spawn the python3 pty driver");
    child
        .stdin
        .as_mut()
        .expect("piped stdin")
        .write_all(actions.as_bytes())
        .expect("write the pty actions");
    // Dropping stdin ends the action stream; pty_drive.py exits with the
    // child's status (0 = clean exit — Ctrl-] leaves the session clean).
    let status = child.wait().expect("wait for the pty driver");
    assert!(status.success(), "the pty session ended badly: {status}");

    let cap = std::fs::read(&capture).expect("the pty capture must exist");
    let text = String::from_utf8_lossy(&cap);
    assert!(
        text.contains("64K CP/M 2.2"),
        "the bare path must boot CP/M (no sign-on): {text}"
    );
    assert!(text.contains("A>"), "the A> prompt is missing: {text}");
    assert!(
        text.contains("A: PIP"),
        "DIR did not list the tools: {text}"
    );
    assert!(
        dir.join("cpm.img").is_file(),
        "the first run must create cpm.img in the cwd"
    );
    dir
}

#[test]
fn bare_i8080_boots_cpm_on_the_8080_and_ctrl_bracket_quits() {
    bare_session("i8080", &[]);
}

#[test]
fn bare_cpu_z80_boots_cpm_on_the_z80() {
    // The same bare session on the Z80 core: CP/M is 8080 code and runs
    // unchanged on the Z80 (z05_boot_cpu proves the boot side).
    bare_session("z80", &["--cpu", "z80"]);
}

#[test]
fn bare_unknown_cpu_is_one_line_error_exit_1() {
    // The `cpm` contract on the bare path: the cpu error wins (even without
    // a terminal), is exactly one line, and names 8080 before z80.
    let out = Command::new(env!("CARGO_BIN_EXE_i8080"))
        .args(["--cpu", "ppc"])
        .output()
        .expect("failed to run the i8080 binary");
    assert!(!out.status.success(), "unknown --cpu must exit 1");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        combined.lines().count(),
        1,
        "exactly one line: {combined:?}"
    );
    let (a, b) = (combined.find("8080"), combined.find("z80"));
    assert!(
        matches!((a, b), (Some(x), Some(y)) if x < y),
        "one line must name 8080 before z80: {combined}"
    );
}
