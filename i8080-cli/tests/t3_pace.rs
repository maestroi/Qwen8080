//! T3 fix: interactive CP/M input at a normal typing pace — a command typed
//! one key at a time with a pause between keys (the reporter's style: tmux
//! `send-keys -l D`, ~0.4 s, `I`, ~0.4 s, `R`, Enter) must run as ONE whole
//! command, not as every key its own command. The defect: BDOS fn 10's
//! `readidle` ended a buffered line on console idle when exactly ONE char was
//! buffered (the bare-command crutch), so at a human pace `A>D` -> `D?` ->
//! `A>I` -> `I?` -> `A>R` -> `R?` instead of the directory (GOAL outcome 3).
//! Reference: real CP/M's fn-10 line ends only on CR (DRI OS3BDOS `readn0`:
//! cr/lf/`readen`, ctlz/`readzf`; console idle keeps waiting).
//!
//! Headless shape of the reporter's pace: push one key, step until the guest
//! blocks on the open bus (the tty session's "user paused" moment — two
//! consecutive idle CONINs), then push the next key. The keys schedule feeds
//! on demand, so a paced run must go through the bus directly.

use i8080_cli::boot::BootMachine;
use std::path::PathBuf;

fn image(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("opencode-t3-pace-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join(name);
    std::fs::write(&p, i8080_cli::mkdisk::build_image()).unwrap();
    p
}

fn has(hay: &[u8], needle: &[u8]) -> bool {
    !hay.is_empty() && hay.len() >= needle.len() && hay.windows(needle.len()).any(|w| w == needle)
}

/// Boot to the prompt, then type `keys` one at a time with a console-idle
/// gap between each key (the reporter's pace); return every console byte.
fn run_paced(name: &str, keys: &[&[u8]]) -> Vec<u8> {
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
    for (i, k) in keys.iter().enumerate() {
        m.bus.blocked = false;
        m.bus.push_input(k);
        // The last key (the CR) runs the command: DIR's directory read needs
        // the t2_terminal budget; an idle gap settles in a few steps.
        let cap = if i + 1 == keys.len() {
            400_000
        } else {
            100_000
        };
        for _ in 0..cap {
            m.step().unwrap();
            out.extend(m.bus.take_output());
            if m.bus.blocked {
                break; // guest idled on the open bus: the pause happened
            }
        }
    }
    out
}

#[test]
fn dir_typed_one_key_at_a_time_runs_as_one_command() {
    // D, pause, I, pause, R, pause, Enter: the real CCP's directory listing
    // (GOAL outcome 3's `A: PIP      COM :` — the reference verdict), the
    // whole line echoed on one prompt, and none of the defect's per-key
    // `D?`/`I?`/`R?` shapes.
    let out = run_paced("t3-dir.img", &[b"D", b"I", b"R", b"\r"]);
    assert!(
        has(&out, b"A: PIP      COM :"),
        "DIR typed one key at a time did not list the directory: {out:?}"
    );
    assert!(
        has(&out, b"A>DIR"),
        "the line was not echoed whole on one prompt: {out:?}"
    );
    assert!(
        !has(&out, b"D?"),
        "the first key ran as its own command (the T3 defect): {out:?}"
    );
}

#[test]
fn single_char_with_a_pause_waits_for_its_cr() {
    // One char then a long pause: the line must NOT execute (the old crutch
    // ran it — "D?"); it waits for its <cr> the way real CP/M does.
    let out = run_paced("t3-single.img", &[b"D"]);
    assert!(has(&out, b"D"), "the echo vanished: {out:?}");
    assert!(
        !has(&out, b"D?"),
        "console idle executed the single char (the T3 defect): {out:?}"
    );
}
