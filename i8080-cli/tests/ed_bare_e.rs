//! The bare-`E` item (PLAN M7 follow-up): ED's `E` must save and exit on the
//! bare key, as GOAL outcome 6 documents ("I, type a line, Ctrl-Z, then E to
//! save" — no Enter). The check's byte stream ends `^Z` `E` (bare) `TYPE
//! T.ASM`⏎; the saved file must show under TYPE.
//!
//! Reference ED (the shipped DRI ED.COM) reads commands with BDOS fn 10 (line
//! mode) — traced: every command line arrives as one fn-10 read. A bare `E`
//! (no <cr>) therefore never terminates the line, and the next keystroke
//! glues onto it ("ETYPE T.ASM" -> `BREAK "?" AT E`). The console going idle
//! must end a pending fn-10 line the way <cr> does, so `E` reaches ED as the
//! complete one-character command it is.

use i8080_cli::boot::{run_headless, BootMachine, Key};
use std::path::PathBuf;

fn image(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("opencode-ed-bare-e");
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
fn bare_e_after_ctrl_z_saves_and_exits() {
    // The item's check, byte for byte: I, HELLO+Enter, ^Z, bare E (no Enter),
    // TYPE T.ASM+Enter. TYPE must show the inserted line — which only happens
    // if the bare E saved and exited ED before TYPE was typed.
    //
    // The idle pulse (an event with no bytes) stands in for the console going
    // quiet: in a tty session that is what happens after a bare key (no more
    // keystrokes), and CONIN then reads the open bus. BDOS fn 10 ends the
    // open line on console idle, so the bare E reaches ED as the complete
    // command it is — no Enter needed.
    let keys = vec![
        txt("ED T.ASM"),
        enter(),
        txt("I"),
        txt("HELLO"),
        enter(),
        (1, vec![0x1A]), // ^Z
        txt("E"),        // bare E — no Enter
        (60, vec![]),    // console idle: open bus ends the buffered line
        txt("TYPE T.ASM"),
        enter(),
    ];
    let out = run("ed-bare-e.img", &keys);
    let lines: Vec<&str> = out.split('\n').map(|l| l.trim_end_matches('\r')).collect();
    assert!(
        lines.contains(&"HELLO"),
        "the bare E did not save+exit (TYPE showed no line):\n{out:?}"
    );
}
