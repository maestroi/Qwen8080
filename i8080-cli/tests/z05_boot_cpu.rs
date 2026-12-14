//! M11 (ACCEPTANCE M5): `boot` accepts `--cpu 8080|z80` and the Z80 core
//! runs the real CP/M system from the image — a .COM typed at `A>` executes
//! on the selected core and the session returns to `A>`. Ground truth, not
//! self-golden: the hand-assembled JR probe's expected output follows the
//! documented semantics — 0x18 is JR on the Z80 (taken: prints `Y`) and an
//! invalid no-op on the 8080 (falls through: prints `X`) — and the flag
//! contract matches M1's (one line naming both values, exit 1). Red before
//! the wiring: `boot --cpu z80 <img>` falls into the positional list and dies
//! with "expected one or two images".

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
    let dir = std::env::temp_dir().join(format!("i8080-z05cpu-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// One line naming `8080` before `z80` (M1's contract, reused for boot).
fn names_both_values(text: &str) -> bool {
    text.lines().any(|l| match (l.find("8080"), l.find("z80")) {
        (Some(a), Some(b)) => a < b,
        _ => false,
    })
}

/// The JR probe: `JR +10` / MVI A,'X'; print / RET / NOP / MVI A,'Y'; print /
/// RET — a 0100h .COM. Z80: the JR is taken, `Y` prints; 8080: 0x18 is an
/// invalid no-op, the fall-through prints `X` (its displacement byte 0x0A =
/// LDAX B is a harmless read, overwritten by the very next MVI). Documented
/// semantics (z80-mini's precedent), not this program's output. Two traps
/// pinned by experiment on the boot path: real BDOS clobbers B on every call
/// (DRI's `goback` returns the value in BA — `mov b,h` — and the quick
/// runner's CpmBus trap hides it), so no probe may keep a loop counter in B
/// across CALL 5; and this core's 8080 decode implements F7h (RST 6), F9h
/// (SPHL), F2h (conditional jump) and friends, so relative-jump displacements
/// must not land on them when the 8080 falls through.
const JR_PROG: &[u8] = &[
    0x18, 0x0A, // JR +10 (Z80 -> 010C); 8080: no-op
    0x3E, b'X', // MVI A,'X'
    0x0E, 0x02, // MVI C,2
    0x5F, // MOV E,A
    0xCD, 0x05, 0x00, // CALL 5 (BDOS fn 2)
    0xC9, // RET
    0x00, // NOP padding
    0x3E, b'Y', // MVI A,'Y' (the Z80's landing)
    0x0E, 0x02, // MVI C,2
    0x5F, // MOV E,A
    0xCD, 0x05, 0x00, // CALL 5
    0xC9, // RET
];

/// mkdisk + put the probe + boot headless with the command typed at A>;
/// returns (rc, stdout, stderr).
fn boot_headless(dir: &Path, img: &Path, extra: &[&str]) -> (i32, String, String) {
    let com = dir.join("JRP.COM");
    std::fs::write(&com, JR_PROG).unwrap();
    let (rc, _o, err) = i8080(&["mkdisk", "--force", img.to_str().unwrap()], dir);
    assert_eq!(rc, 0, "mkdisk failed: {err}");
    let (rc, _o, err) = i8080(
        &["disk", "put", img.to_str().unwrap(), com.to_str().unwrap()],
        dir,
    );
    assert_eq!(rc, 0, "disk put failed: {err}");
    let keys = dir.join("keys.txt");
    std::fs::write(&keys, "100 JRP\n100 \n").unwrap();
    let mut args = vec!["boot", "--headless", "--keys", keys.to_str().unwrap()];
    args.extend_from_slice(extra);
    args.push("--until");
    args.push(if extra.contains(&"--cpu") && extra[1] == "z80" {
        "Y"
    } else {
        "X"
    });
    args.push(img.to_str().unwrap());
    i8080(&args, dir)
}

#[test]
fn help_boot_line_names_the_cpu_flag() {
    let (rc, out, _err) = i8080(&["--help"], &scratch("help"));
    assert_eq!(rc, 0);
    let line = out
        .lines()
        .find(|l| l.contains("boot"))
        .unwrap_or_else(|| panic!("no boot line in usage: {out}"));
    assert!(
        line.contains("--cpu"),
        "the boot usage line must name --cpu: {line}"
    );
}

#[test]
fn boot_unknown_cpu_is_one_line_error_exit_1() {
    let dir = scratch("badcpu");
    let img = dir.join("z05-bad.img");
    std::fs::write(&img, Vec::new()).unwrap();
    let (rc, out, err) = i8080(&["boot", "--cpu", "ppc", img.to_str().unwrap()], &dir);
    assert_eq!(rc, 1, "unknown --cpu must exit 1 (stdout: {out})");
    let combined = format!("{out}{err}");
    assert_eq!(
        combined.lines().count(),
        1,
        "exactly one line, got: {combined:?}"
    );
    assert!(
        names_both_values(&combined),
        "one line must name 8080 before z80: {combined}"
    );
}

#[test]
fn boot_z80_runs_the_jr_probe_on_the_z80_core() {
    let dir = scratch("z80");
    let img = dir.join("z05-z80.img");
    let (rc, out, err) = boot_headless(&dir, &img, &["--cpu", "z80"]);
    assert_eq!(rc, 0, "boot --cpu z80 headless exited {rc}: {err}\n{out}");
    assert!(
        out.contains("Y"),
        "the Z80 core must take the JR (Y prints), got: {out}"
    );
    assert!(
        !out.contains('X'),
        "the 8080 fall-through must not also run: {out}"
    );
    assert!(
        out.contains("A>"),
        "the session must reach the prompt: {out}"
    );
}

#[test]
fn boot_default_8080_runs_the_same_probe_as_8080() {
    // The flag must actually select the core: the default stays 8080, where
    // 0x18 is a no-op and the probe prints X, never Y.
    let dir = scratch("8080");
    let img = dir.join("z05-8080.img");
    let (rc, out, err) = boot_headless(&dir, &img, &[]);
    assert_eq!(rc, 0, "boot headless exited {rc}: {err}\n{out}");
    assert!(
        out.contains("X") && !out.contains('Y'),
        "default 8080 must print X (no JR), got: {out}"
    );
}
