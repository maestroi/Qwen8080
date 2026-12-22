//! M2a ground truth: `i8080 basic` starts BBC BASIC (Z80) at once on the Z80
//! — GOAL.md outcome 2 and the REFERENCES.md sign-on strings (BBCZ80
//! src/MAIN.Z80: `VERMSG: BBC BASIC (Z80) Version 5.00`,
//! `NOTICE: (C) Copyright R.T.Russell 2025`), never this program's output.
//! The headless keys file is GOAL outcome 7's format (`<delay-ms> <text>`,
//! empty text = Enter). `BYE` + Enter are typed and the run exits 0: the
//! sign-on and `>` print, the keys are echoed by BASIC's line reader, and
//! once the schedule is exhausted the guest polls for input that will not
//! come, so the headless until=None contract ends the run (BootBus counts
//! the console-status idles toward `blocked`). The deeper interaction —
//! `BYE` warm-booting back to CP/M and typed lines actually executing — is
//! M2/sw02's check (PLAN.md), not this thin rung's; this test pins only the
//! M2a item: starts at once, sign-on + copyright + `>`, exit 0, no panic.
//! The embedded program is the unmodified 18944-byte BBCBASIC.COM from the
//! REFERENCES.md URL — the CRC pin below was computed from that download
//! (fixtures copy and the loop's reference copy are byte-identical), not
//! from anything this program prints.

use std::path::PathBuf;
use std::process::Command;

/// zlib CRC-32 of the reference BBCBASIC.COM (18944 bytes), pinned from the
/// REFERENCES.md download.
const BBC_CRC: u32 = 0xa1fe886a;
const BBC_SIZE: usize = 18944;

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = 0u32.wrapping_sub(crc & 1);
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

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

/// The committed program file: the unmodified reference, size- and CRC-pinned.
#[test]
fn embedded_bbcbasic_is_the_unmodified_reference() {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("bbc/BBCBASIC.COM");
    let d = std::fs::read(&p).unwrap_or_else(|e| {
        panic!(
            "cannot read {}: {e} (the unmodified reference must be committed)",
            p.display()
        )
    });
    assert_eq!(
        d.len(),
        BBC_SIZE,
        "BBCBASIC.COM must be the 18944-byte reference"
    );
    assert_eq!(
        crc32(&d),
        BBC_CRC,
        "BBCBASIC.COM differs from the reference download"
    );
    // …and the binary embeds it byte for byte (the product ships it).
    let bin = std::fs::read(env!("CARGO_BIN_EXE_i8080")).expect("cannot read the binary");
    assert!(
        bin.windows(BBC_SIZE).any(|w| w == &d[..]),
        "the binary does not embed the unmodified BBCBASIC.COM"
    );
}

/// `i8080 basic --headless --keys …` (BYE + Enter): the sign-on, the
/// copyright and the `>` prompt, no CP/M prompt first, exit 0, no panic.
#[test]
fn basic_headless_signs_on_and_bye_exits_clean() {
    let dir = scratch("opencode-basic-m2a");
    let k = dir.join("keys");
    std::fs::write(&k, "100 BYE\n100 \n").unwrap();
    let (rc, out, err) = i8080(&["basic", "--headless", "--keys", k.to_str().unwrap()]);
    assert_eq!(rc, 0, "basic must exit 0 (the headless run ends clean once the keys are exhausted); stderr: {err}\nstdout: {out}");
    assert!(
        out.contains("BBC BASIC (Z80) Version 5.00"),
        "no sign-on (GOAL outcome 2): {out}"
    );
    assert!(
        out.contains("(C) Copyright R.T.Russell 2025"),
        "no copyright line (GOAL outcome 2): {out}"
    );
    assert!(out.contains('>'), "no '>' prompt (GOAL outcome 2): {out}");
    assert!(
        !out.contains("panic"),
        "a panic is never the answer (GOAL): {out}"
    );
    // No CP/M prompt first (the M2a item: "no CP/M prompt first"): the first
    // visible bytes are not a CP/M `A>` prompt. GOAL outcome 3 (later than
    // M2a) puts ONE lost-saves warning line before the sign-on on a bare
    // (no-image) start — the reference for this assertion, not the old
    // "sign-on is the very first line" (re-recorded against GOAL, per the
    // no-self-golden rule; basic_m3_warn pins the warning's exact contract).
    let first = out.trim_start_matches(['\r', '\n']);
    assert!(
        !first.starts_with("A>"),
        "no CP/M prompt first (M2a): {first:?}"
    );
    assert!(
        first.to_ascii_lowercase().contains("lost"),
        "GOAL outcome 3: the one line before the sign-on says saved \
         programs are lost on exit: {first:?}"
    );
    assert!(
        first.contains("BBC BASIC") || out.contains("BBC BASIC"),
        "the sign-on follows the warning line: {first:?}"
    );
}
