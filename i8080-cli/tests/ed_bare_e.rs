//! ED's `E` saves and exits (GOAL outcome 6: "I, type a line, Ctrl-Z, then
//! `E` to save"). The check's byte stream ends `^Z` `E`⏎ `TYPE T.ASM`⏎; the
//! saved file must show under TYPE.
//!
//! Reference ED (the shipped DRI ED.COM) reads commands with BDOS fn 10 (line
//! mode), and real CP/M's fn-10 line ends only on CR. Re-recorded in the T3
//! increment: the old form sent a bare `E` plus an idle pulse that ended the
//! line on console idle (the bare-command crutch) — at a human typing pace
//! that ran every key as its own command (T3: `A>D`/`D?`/`A>I`/`I?` instead
//! of the directory). The reference form is `E` + its <cr>; a bare `E` with a
//! pause stays pending until Enter (t3_pace pins that side).

use i8080_cli::boot::{run_headless, BootMachine, Key};
use std::path::PathBuf;

fn image(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("opencode-ed-bare-e-{}", std::process::id()));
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
fn e_after_ctrl_z_with_its_cr_saves_and_exits() {
    // The item's check, byte for byte: I, HELLO+Enter, ^Z, E+Enter, TYPE
    // T.ASM+Enter. TYPE must show the inserted line — which only happens if
    // E saved and exited ED before TYPE was typed.
    let keys = vec![
        txt("ED T.ASM"),
        enter(),
        txt("I"),
        txt("HELLO"),
        enter(),
        (1, vec![0x1A]), // ^Z ends the insert line (readzf)
        txt("E"),
        enter(), // E's <cr> — the reference line ending (T3 re-record)
        txt("TYPE T.ASM"),
        enter(),
    ];
    let out = run("ed-bare-e.img", &keys);
    let lines: Vec<&str> = out.split('\n').map(|l| l.trim_end_matches('\r')).collect();
    assert!(
        lines.contains(&"HELLO"),
        "E did not save+exit (TYPE showed no line):\n{out:?}"
    );
}
