//! fix: the ED save plays with a bare `E` (no <cr>) — the uxe/uxc/uxg tmux
//! plays' shape: `I`/`i`, type a line + <cr>, `^Z`, `E` (no <cr>), then the
//! next command. GOAL outcome 6's workflow is "`I`, type a line, Ctrl-Z, then
//! `E` to save" — no <cr> after the `E`. Real CP/M's fn-10 line ends only on
//! CR, so a bare `E` stays pending (T3's fix: idle ends no line — every paced
//! key would otherwise run as its own command). The reconciling rule: a line
//! ended by <ENDFILE> (^Z, ED's terminator) arms the next fn-10 line to end on
//! console idle — the pause after `^Z` means "run it", so the bare `E` saves
//! and exits; paced typing without a ^Z never arms (t3_pace stays green), and
//! a real <cr> disarms. Shape: one key at a time with the guest's console-idle
//! pause between keys — the tty session's shape, headless (the keys schedule
//! feeds on demand, so a paced play must drive the bus directly).

use i8080_cli::boot::BootMachine;
use std::path::PathBuf;

fn image(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("opencode-ed-bare-e-idle-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join(name);
    std::fs::write(&p, i8080_cli::mkdisk::build_image()).unwrap();
    p
}

fn has(hay: &[u8], needle: &[u8]) -> bool {
    !hay.is_empty() && hay.len() >= needle.len() && hay.windows(needle.len()).any(|w| w == needle)
}

/// Boot to the prompt, then type `keys` one at a time with a console-idle gap
/// between each key (the tty session's pace); return every console byte.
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
        // The last key's command (TYPE's file read) needs the bigger budget.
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

/// The uxe play: upper-case `I`, HELLO + <cr>, ^Z, bare `E`, TYPE T.ASM + <cr>
/// — TYPE must show the saved line (only possible if the bare `E` ended ED's
/// edit, saved, and rebooted before TYPE was typed).
#[test]
fn bare_e_after_ctrl_z_saves_and_exits_upper_i() {
    let out = run_paced(
        "uxe.img",
        &[
            b"ED T.ASM\r",
            b"I",
            b"HELLO\r",
            b"\x1a",
            b"E",
            b"TYPE T.ASM\r",
        ],
    );
    assert!(
        has(&out, b"A>TYPE T.ASM"),
        "the bare E did not save+exit (TYPE never ran): {out:?}"
    );
    assert!(has(&out, b"HELLO"), "TYPE showed no saved line: {out:?}");
}

/// The uxc play: lower-case `i`, MiXeD CaSe + <cr>, ^Z, bare `E`, TYPE C.TXT —
/// the saved file TYPEs back with the typed case (GOAL's "typed as is").
#[test]
fn bare_e_after_ctrl_z_saves_typed_case_lower_i() {
    let out = run_paced(
        "uxc.img",
        &[
            b"ED C.TXT\r",
            b"i",
            b"MiXeD CaSe\r",
            b"\x1a",
            b"E",
            b"TYPE C.TXT\r",
        ],
    );
    assert!(
        has(&out, b"A>TYPE C.TXT"),
        "the bare E did not save+exit (TYPE never ran): {out:?}"
    );
    assert!(
        has(&out, b"MiXeD CaSe"),
        "TYPE did not show the typed case: {out:?}"
    );
}

/// The arm is ^Z-scoped, not a return of the old crutch: with no ^Z in the
/// session, paced keys at the prompt never execute on idle (the T3 defect
/// shape) — D, pause, I, pause, R, pause, <cr> lists the directory whole.
#[test]
fn paced_keys_without_ctrl_z_still_wait_for_their_cr() {
    let out = run_paced("t3.img", &[b"D", b"I", b"R", b"\r"]);
    assert!(
        has(&out, b"A: PIP      COM :"),
        "DIR typed one key at a time did not list: {out:?}"
    );
    assert!(
        !has(&out, b"D?"),
        "the first key ran on idle (T3 defect): {out:?}"
    );
}
