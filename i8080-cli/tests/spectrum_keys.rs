//! M2a — the terminal→Spectrum key map: GOAL "Conventions" names the keys a
//! terminal sends — letters, digits, SPACE and ENTER are the Spectrum keys of
//! the same name, the shift keys are held modifiers, arrows are the
//! CAPS SHIFT+5/6/7/8 chords (the BASIC manual's keyboard: left 5, right 6,
//! up 7, down 8) and a typed symbol is its key combo (for `"`: SYMBOL
//! SHIFT+P; backspace = DELETE = CAPS SHIFT+0). Ground truth is GOAL's
//! keyboard facts (the A8–A15 map), not this program's output. These tests
//! pin the headless keys file's parsing of those names and one end-to-end
//! chord run through the public runner.

use std::path::{Path, PathBuf};

use i8080_cli::spectrum::{parse_keys, run_headless, SP48_ROM};

fn dir() -> PathBuf {
    let d = std::env::temp_dir().join(format!("opencode-spectrum-keys-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn keys_file(name: &str, content: &str) -> PathBuf {
    let p = dir().join(name);
    std::fs::write(&p, content).unwrap();
    p
}

fn events(path: &Path) -> Vec<(u64, u8, u8, bool)> {
    parse_keys(path)
        .unwrap()
        .iter()
        .map(|e| (e.frame, e.row, e.bit, e.pressed))
        .collect()
}

/// GOAL "Conventions": the arrow keys are CAPS SHIFT+5/6/7/8 — left 5,
/// right 6, up 7, down 8. Each arrow name expands to the held modifier
/// first, then the digit (row 3 = 1 2 3 4 5, row 4 = 0 9 8 7 6 per GOAL's
/// A8–A15 map).
#[test]
fn arrow_names_are_caps_shift_chords() {
    let p = keys_file(
        "arrows",
        "10 up press\n20 down press\n30 left press\n40 right press\n",
    );
    assert_eq!(
        events(&p),
        vec![
            (10, 0, 0, true),
            (10, 4, 3, true), // up = CAPS SHIFT + 7
            (20, 0, 0, true),
            (20, 4, 2, true), // down = CAPS SHIFT + 8
            (30, 0, 0, true),
            (30, 3, 4, true), // left = CAPS SHIFT + 5
            (40, 0, 0, true),
            (40, 4, 4, true), // right = CAPS SHIFT + 6
        ]
    );
}

/// GOAL "Conventions": a symbol is sent as the combination that prints it —
/// `"` is SYMBOL SHIFT+P — and backspace is DELETE = CAPS SHIFT+0. A chord
/// presses its keys in order (modifier first) and releases them the same
/// way; the shift keys themselves stay mappable as held modifiers.
#[test]
fn symbol_chords_press_the_modifier_first() {
    let p = keys_file(
        "chords",
        "10 symbol+p press\n20 symbol+p release\n30 caps+0 press\n",
    );
    assert_eq!(
        events(&p),
        vec![
            (10, 7, 1, true),
            (10, 5, 0, true), // SYMBOL SHIFT, then P
            (20, 7, 1, false),
            (20, 5, 0, false), // released the same way
            (30, 0, 0, true),
            (30, 4, 0, true), // CAPS SHIFT, then 0 = DELETE
        ]
    );
}

/// The same-name keys still parse to one event each (letters, digits, SPACE,
/// ENTER, the two shift keys), and unknown names / malformed lines still
/// error one line naming the file, the line and the problem.
#[test]
fn plain_keys_and_bad_lines_are_unchanged() {
    let p = keys_file(
        "plain",
        "1 P press\n2 SPACE press\n3 ENTER press\n4 caps press\n5 symbol press\n",
    );
    let pos: Vec<(u8, u8)> = parse_keys(&p)
        .unwrap()
        .iter()
        .map(|e| (e.row, e.bit))
        .collect();
    assert_eq!(pos, vec![(5, 0), (7, 0), (6, 0), (0, 0), (7, 1)]);

    let err = parse_keys(&keys_file("bad-key", "10 foo press\n")).unwrap_err();
    assert!(err.contains("unknown key"), "{err}");
    let err = parse_keys(&keys_file("bad-fields", "10 p\n")).unwrap_err();
    assert!(err.contains("line 1"), "{err}");
}

/// End to end through the public runner: a CAPS SHIFT chord key runs headless
/// and writes the 352x288 picture — the key map reaching the machine.
#[test]
fn headless_run_with_a_chord_writes_the_picture() {
    let k = keys_file("e2e-keys", "200 up press\n201 up release\n");
    let png = dir().join("e2e.png");
    run_headless(SP48_ROM, 300, &png, Some(&k)).expect("headless run with a chord key");
    assert!(
        png.metadata().unwrap().len() > 256 * 192,
        "the picture must be screen-plus-border"
    );
}
