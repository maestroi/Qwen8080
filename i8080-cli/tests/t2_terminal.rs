//! T2 fix: CP/M terminal input handling — the real CCP prints exactly one
//! prompt per command (GOAL outcome 3: sign-on then `A>`, one per command).
//! The defect: BDOS fn 10's `readidle` ended the line on console idle even
//! with ZERO buffered characters (the `cpi 02h! jnc readnx` guard let blen=0
//! fall through to `readen`), so every idle at the prompt emitted a phantom
//! CR + an empty-command re-prompt — two bare `A>` lines per command in the
//! tty session, the ticket's duplicate-prompt symptom.
//!
//! These tests pin the reference behaviour headless through the public API:
//! consecutive commands, an empty command, backspace editing (the 7bc9d16
//! path must survive), and the `--trace-keys` flag logging key bytes in hex.

use i8080_cli::boot::BootMachine;
use std::path::PathBuf;
use std::process::Command;

fn image(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("opencode-t2-terminal-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join(name);
    std::fs::write(&p, i8080_cli::mkdisk::build_image()).unwrap();
    p
}

/// Boot to the first `A>`, then push each phase (bytes) and step a long
/// while after it; return every console byte the guest made.
fn run_phases(name: &str, phases: &[&[u8]]) -> Vec<u8> {
    let mut m = BootMachine::new(&image(name), None).unwrap();
    let mut out: Vec<u8> = Vec::new();
    for _ in 0..1_000_000 {
        m.step().unwrap();
        out.extend(m.bus.take_output());
        if has(&out, b"A>") {
            break;
        }
    }
    assert!(has(&out, b"A>"), "no prompt: {out:?}");
    for phase in phases {
        m.bus.push_input(phase);
        for _ in 0..300_000 {
            m.step().unwrap();
            out.extend(m.bus.take_output());
        }
    }
    out
}

fn count(hay: &[u8], needle: &[u8]) -> usize {
    if needle.is_empty() || hay.len() < needle.len() {
        return 0;
    }
    hay.windows(needle.len()).filter(|w| *w == needle).count()
}

fn has(hay: &[u8], needle: &[u8]) -> bool {
    count(hay, needle) > 0
}

/// The phantom shape: prompt, the idle's phantom CR, the empty-command
/// crlf, then a second prompt — console idle re-prompting without a key.
const PHANTOM: &[u8] = b"A>\r\r\nA>";

#[test]
fn consecutive_commands_show_one_prompt_each() {
    // DIR then TYPE ZZZ.NNN typed consecutively (no Backspace): the reference
    // verdicts appear, each command is echoed on its prompt line, and exactly
    // one prompt per command boundary — three `A>` total (boot + after each).
    let out = run_phases("t2-consec.img", &[b"DIR\r", b"TYPE ZZZ.NNN\r"]);
    assert!(
        has(&out, b"A: PIP      COM :"),
        "DIR verdict missing: {out:?}"
    );
    assert!(has(&out, b"NO FILE"), "TYPE verdict missing");
    assert!(has(&out, b"A>DIR"), "DIR not echoed on a prompt");
    assert!(has(&out, b"A>TYPE ZZZ.NNN"), "TYPE not echoed on a prompt");
    assert_eq!(
        count(&out, PHANTOM),
        0,
        "console idle re-prompted (phantom CR + empty-command loop): {out:?}"
    );
    assert_eq!(count(&out, b"A>"), 3, "not one prompt per command: {out:?}");
}

#[test]
fn empty_command_gives_one_cr_and_one_reprompt() {
    // Enter on an empty line: exactly one CR per Enter (BDOS readen echoes
    // the CR) and one re-prompt — then the session waits for a real key. No
    // phantom loop afterwards (the old blen=0 idle kept re-prompting).
    let out = run_phases("t2-empty.img", &[b"\r"]);
    assert_eq!(
        count(&out, PHANTOM),
        1,
        "the empty Enter did not give one CR + one re-prompt: {out:?}"
    );
    assert_eq!(
        count(&out, b"A>"),
        2,
        "empty command re-prompted too often: {out:?}"
    );
}

#[test]
fn backspace_edited_line_executes_once_after_fix() {
    // QQ + Backspace + Z + Enter edits to "QZ" and executes it once (the
    // 7bc9d16 edit path survives), with one prompt per command boundary —
    // no phantom re-prompt from the idle after the executed line.
    let out = run_phases("t2-bs.img", &[b"QQ\x08Z\r"]);
    assert!(
        has(&out, b"\x08 \x08"),
        "Backspace did not erase visibly: {out:?}"
    );
    assert!(has(&out, b"QZ?"), "edited line did not execute: {out:?}");
    assert_eq!(
        count(&out, PHANTOM),
        0,
        "console idle re-prompted after the edited line: {out:?}"
    );
    assert_eq!(count(&out, b"A>"), 2, "not one prompt per command: {out:?}");
}

#[test]
fn trace_flag_logs_key_bytes_hex() {
    // `--trace-keys` logs the incoming keyboard bytes in hex (the ticket's
    // trace flag), without disturbing the console output itself.
    let dir = std::env::temp_dir().join(format!("opencode-t2-terminal-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let img = dir.join("t2-trace.img");
    std::fs::write(&img, i8080_cli::mkdisk::build_image()).unwrap();
    let keys = dir.join("t2-trace.keys");
    std::fs::write(&keys, "100 DIR\n100 \n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_i8080"))
        .args([
            "boot",
            "--headless",
            "--trace-keys",
            "--keys",
            keys.to_str().unwrap(),
            img.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        err.contains("44 49 52"),
        "DIR bytes not traced in hex (rc {:?}): {err}",
        out.status.code()
    );
    assert!(
        err.contains("0d"),
        "the Enter byte not traced in hex: {err}"
    );
    assert!(
        stdout.contains("A: PIP      COM :"),
        "console output disturbed by the trace: {stdout}"
    );
}
