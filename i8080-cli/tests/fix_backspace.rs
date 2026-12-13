//! fix: Backspace erases visibly — the host DEL at the `A>` prompt (Ctrl-H to
//! the guest) erases the last typed char with no stray `?` (GOAL conventions:
//! "The host terminal's Backspace key (DEL, 7Fh) is passed to CP/M as Ctrl-H
//! (08h), so it erases visibly").
//!
//! Two defects stood in the way, both reproduced here headless:
//!
//! 1. BDOS fn 10 ended ANY buffered line on console idle (the bare-command
//!    crutch), so "QQ" + a pause executed as a command — the stray `?` the ux
//!    play saw (`QQ?`). The crutch is for bare command characters only (ED's
//!    `E`): the idle may end a line of exactly ONE buffered character; two or
//!    more (or none) wait for their <cr>, the way real CP/M does.
//! 2. After a Backspace the user is editing the line — an edited line must
//!    survive the idle that follows until Enter. The tty session tells the
//!    machine so (push_input sees the 08h) and the machine withholds the open
//!    bus (CONIN rolls back), so the guest never sees console idle while
//!    editing.

use i8080_cli::boot::BootMachine;
use std::path::PathBuf;

fn image(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("opencode-fix-backspace");
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join(name);
    std::fs::write(&p, i8080_cli::mkdisk::build_image()).unwrap();
    p
}

/// Boot to the `A>` prompt, type `pre`, step a long while (console idle),
/// then type `post` and step again; return every console byte the guest made.
fn boot_and_type(name: &str, pre: &[u8], post: &[u8]) -> Vec<u8> {
    let mut m = BootMachine::new(&image(name), None).unwrap();
    let mut out: Vec<u8> = Vec::new();
    for _ in 0..1_000_000 {
        m.step().unwrap();
        out.extend(m.bus.take_output());
        if out.windows(2).any(|w| w == b"A>") {
            break;
        }
    }
    assert!(out.windows(2).any(|w| w == b"A>"), "no prompt: {out:?}");
    m.bus.push_input(pre);
    for _ in 0..200_000 {
        m.step().unwrap();
        out.extend(m.bus.take_output());
    }
    m.bus.push_input(post);
    for _ in 0..200_000 {
        m.step().unwrap();
        out.extend(m.bus.take_output());
    }
    out
}

#[test]
fn typed_pair_survives_console_idle() {
    // "QQ" then idle: the line must NOT execute (no stray "QQ?"). Old code:
    // console idle ended any buffered line, so the pair ran as a command.
    let out = boot_and_type("bb-pair.img", b"QQ", b"");
    assert!(
        out.windows(2).any(|w| w == b"QQ"),
        "the echo vanished: {out:?}"
    );
    assert!(
        !out.windows(3).any(|w| w == b"QQ?"),
        "console idle executed the typed line (stray ?): {out:?}"
    );
}

#[test]
fn backspace_erases_visibly_with_no_stray_question() {
    // "QQ" + DEL(0x08): the guest erases one char visibly (BS space BS on the
    // wire) and the edited line "Q" survives the idle that follows — the final
    // screen is "A>Q " with no "?" anywhere (the item's tmux check, headless).
    let out = boot_and_type("bb-erase.img", b"QQ", &[0x08]);
    assert!(out.windows(2).any(|w| w == b"QQ"), "no echo: {out:?}");
    assert!(
        out.windows(3).any(|w| w == b"\x08 \x08"),
        "DEL did not erase visibly (no BS-SP-BS): {out:?}"
    );
    assert!(
        !out.windows(3).any(|w| w == b"QQ?"),
        "stray ? (the typed line executed): {out:?}"
    );
    assert!(
        !out.windows(2).any(|w| w == b"Q?"),
        "the edited line executed after the backspace: {out:?}"
    );
}

#[test]
fn bare_single_char_still_ends_on_idle() {
    // The bare-command crutch survives: exactly one buffered char still ends
    // the line on console idle — CCP runs "E", unknown command -> "E?" (the
    // ED bare-`E` flow depends on it).
    let out = boot_and_type("bb-single.img", b"E", b"");
    assert!(
        out.windows(2).any(|w| w == b"E?"),
        "the single-char line did not end on console idle: {out:?}"
    );
}
