//! fix: typed case survives into CP/M. GOAL.md: "Upper and lower case typed
//! as is (the CCP upper-cases commands itself)". The filed check typed ED's
//! insert command in UPPER case (`I`) and expected the mixed-case line back
//! verbatim — unsatisfiable against the reference tool. DRI ED's own source
//! (cpm2-plm ED.PLM, TESTCASE/UTRAN/READLINE) documents: "IF THE COMMAND IS
//! TYPED IN UPPER CASE, THEN THE DATA WHICH FOLLOWS IS TRANSLATED TO UPPER
//! CASE ... (ALTHOUGH ECHOED IN LOWER CASE, AS TYPED)" — a lower-case `i`
//! leaves TRANSLATE false and stores the text exactly as typed (UPPER
//! initialises FALSE). The emulator already does both; this pins the
//! reference behaviour on both sides so the repaired play (lower-case `i`)
//! is a real regression gate, and the upper-case translation cannot regress
//! into a case-eating console defect.

use i8080_cli::boot::{run_headless, BootMachine, Key};
use std::path::{Path, PathBuf};

fn image(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("opencode-fix-typed-case-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join(name);
    std::fs::write(&p, i8080_cli::mkdisk::build_image()).unwrap();
    p
}

fn run(img: &Path, keys: &[Key]) -> String {
    let mut m = BootMachine::new(img, None).unwrap();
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

/// The item's check, byte for byte: the insert command, the mixed-case line
/// (no Enter — ^Z ends it), ^Z, E+Enter, TYPE C.TXT + Enter. (T3 re-record:
/// the old bare-E + idle-pulse form was the crutch that ran every key typed
/// with a pause as its own command; real CP/M's fn-10 line ends only on CR.)
fn ed_mixed(img: &Path, cmd: &str) -> String {
    let keys = vec![
        txt("ED C.TXT"),
        enter(),
        txt(cmd),
        txt("MiXeD CaSe"),
        (1, vec![0x1A]), // ^Z ends the insert line
        txt("E"),
        enter(), // E + its <cr> (T3 re-record)
        txt("TYPE C.TXT"),
        enter(),
    ];
    run(img, &keys)
}

#[test]
fn lower_case_i_stores_the_typed_case() {
    // The repaired play: `i` (lower case) — ED stores the line exactly as
    // typed, TYPE shows `MiXeD CaSe`, and the saved file's bytes are the
    // typed bytes (GOAL's "typed as is" holds end to end).
    let img = image("case-lower.img");
    let out = ed_mixed(&img, "i");
    let lines: Vec<&str> = out.split('\n').map(|l| l.trim_end_matches('\r')).collect();
    assert!(
        lines.contains(&"MiXeD CaSe"),
        "TYPE did not show the typed case:\n{out:?}"
    );
    let got = std::env::temp_dir()
        .join(format!("opencode-fix-typed-case-{}", std::process::id()))
        .join("got-lower.txt");
    i8080_cli::disk::get_file(&img, std::path::Path::new("C.TXT"), Some(&got))
        .expect("disk get C.TXT");
    let bytes = std::fs::read(&got).unwrap();
    // Re-recorded golden: the old output was the typed bytes + ED's ^Z
    // record padding ("MiXeD CaSe\x1a…"); the fix item's contract (and this
    // increment's reference — ED.PLM FINIS pads with ENDFILE, GOAL 6 wants
    // the typed text back) gives exactly the typed bytes, no padding.
    assert_eq!(
        bytes,
        b"MiXeD CaSe".to_vec(),
        "the saved file lost the typed case: {bytes:?}"
    );
}

#[test]
fn upper_case_i_translates_as_the_reference_documents() {
    // The filed check's input (`I` upper case): DRI ED translates the data
    // that follows to upper case — the shipped reference tool does exactly
    // this (ED.PLM), so the original check was unsatisfiable against the
    // reference, not a console defect. The echo stays as typed.
    let out = ed_mixed(&image("case-upper.img"), "I");
    assert!(
        out.contains("MIXED CASE"),
        "the reference translation did not happen:\n{out:?}"
    );
    assert!(
        out.contains("MiXeD CaSe"),
        "the as-typed echo disappeared:\n{out:?}"
    );
}
