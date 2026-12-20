//! The ED text-entry item: the documented flow from the `: *` prompt must
//! write the file. Two defects stood in the way, both reproduced headless:
//!
//! 1. The check's byte stream `I` `HELLO`⏎ `^Z` `E`⏎ `TYPE T.ASM`⏎ reached
//!    ED as the command lines "IHELLO", "^ZE", "TYPE T.ASM": the ^Z and the
//!    E landed on ONE fn-10 line, so ^Z was an unrecognized command
//!    (`BREAK "?" AT ^Z`) and the E that should have saved was swallowed.
//!    <ENDFILE> must end a console read line the way <CR> does (the DRI
//!    docs: commands are terminated by <ENDFILE> OR <CR>), so "^Z" ends
//!    its own line and "E" is the next command — save and exit.
//!
//! 2. With nothing buffered, CONIN answered the open bus (0FFh); BIOS masks
//!    it to rubout (7Fh). Empty buffer: dropped (M4). But mid-line (fn 10
//!    with blen>0) rubout DELETES the last char and re-echoes it — the tty
//!    capture showed `: *I` become `: *II` and half-typed lines eating
//!    themselves. The emulator now rolls the CONIN instruction back (the
//!    guest stalls and re-executes it once a real key arrives, like hardware
//!    that blocks), so the open bus is never consumed as a character.

use i8080_cli::boot::{run_headless, BootMachine, Key};
use std::path::PathBuf;

fn image(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("opencode-ed-insert-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join(name);
    std::fs::write(&p, i8080_cli::mkdisk::build_image()).unwrap();
    p
}

fn run(img: &str, keys: &[Key]) -> String {
    let mut m = BootMachine::new(&image(img), None).unwrap();
    let mut out: Vec<u8> = Vec::new();
    run_headless(&mut m, None, keys, &mut out).expect("headless run");
    String::from_utf8_lossy(&out).into_owned()
}

fn enter() -> Key {
    (1, vec![0x0D])
}
fn txt(s: &str) -> Key {
    (1, s.as_bytes().to_vec())
}

#[test]
fn the_documented_ed_flow_writes_the_file() {
    // The item's check, byte for byte: I, HELLO+Enter, ^Z, E+Enter,
    // TYPE T.ASM+Enter. TYPE must show the inserted line.
    let keys = vec![
        txt("ED T.ASM"),
        enter(),
        txt("I"),
        txt("HELLO"),
        enter(),
        (1, vec![0x1A]), // ^Z
        txt("E"),
        enter(),
        txt("TYPE T.ASM"),
        enter(),
    ];
    let out = run("ed-flow.img", &keys);
    let lines: Vec<&str> = out.split('\n').map(|l| l.trim_end_matches('\r')).collect();
    assert!(
        lines.contains(&"HELLO"),
        "TYPE T.ASM did not show the inserted line:\n{out:?}"
    );
}

#[test]
fn a_half_typed_line_never_eats_itself() {
    // `AB` with no Enter: fn 10 buffers A and B, then polls CONIN with an
    // empty queue. The open-bus 0FFh must NOT come back as a character
    // (rubout would delete B and re-echo it: the capture grew `ABBA`).
    // Manual stepping: run_headless ends the session at the first blocked
    // step, before the damage; the tty loop keeps stepping while it waits.
    let mut m = BootMachine::new(&image("ed-rubout.img"), None).unwrap();
    let mut out: Vec<u8> = Vec::new();
    for _ in 0..1_000_000 {
        m.step().unwrap();
        out.extend(m.bus.take_output());
        if out.windows(2).any(|w| w == b"A>") {
            break;
        }
    }
    assert!(out.windows(2).any(|w| w == b"A>"), "no prompt: {out:?}");
    m.bus.push_input(b"AB");
    for _ in 0..100_000 {
        m.step().unwrap();
        out.extend(m.bus.take_output());
    }
    let s = String::from_utf8_lossy(&out).into_owned();
    assert!(s.contains("AB"), "the typed chars vanished: {s:?}");
    assert!(
        !s.contains("ABBA"),
        "the open bus was consumed as rubout (re-echo): {s:?}"
    );
}
