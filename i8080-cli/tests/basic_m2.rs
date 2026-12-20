//! M2 ground truth: `i8080 basic --headless --keys …` meets GOAL outcome 2 —
//! the sign-on, the FOR/PRINT/NEXT program's `RUN` (three lines ending in 1,
//! 4 and 9), `LIST` (the three lines), and `BYE` returning to the shell
//! prompt on a clean line with exit 0.
//!
//! Ground truth, not this program's output: the sign-on strings are
//! BBCZ80 src/MAIN.Z80's VERMSG/NOTICE (pinned by basic_m2a); the RUN
//! results are the program's own arithmetic (1, 4, 9); the exit command is
//! BBC BASIC's — in the unmodified reference `BYE` is an OSCLI command
//! (src/CMOS.Z80's COMDS maps 'BY'+'E' to the DIST `BYE` entry = REBOOT =
//! RST 0 -> the CP/M warm boot), so the keys type `*BYE`; the warm boot ends
//! the session (T4 / GOAL outcome 2 as restored in 552d9cb: the emulator
//! leaves back at the host shell — the embedded CP/M is an implementation
//! detail, so its `A>` prompt never comes up; BootBus::wboot_exit). The
//! fixb/idle contract — `blocked` only ends an until=None run once every
//! scheduled key is consumed — is pinned by basic_m2a's two timed keys
//! (a guest idling between them must not end the session); the `*BYE`
//! warm boot takes precedence over the schedule (it is the session's exit).

use std::path::PathBuf;
use std::process::Command;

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

/// Collapse runs of spaces to one and trim — BBC BASIC's LIST re-indents and
/// re-spaces the lines it echoes (GOAL: "LIST shows the three lines").
fn squeezed(line: &str) -> String {
    let mut out = String::new();
    let mut sp = false;
    for c in line.chars() {
        if c == ' ' {
            sp = true;
        } else {
            if sp && !out.is_empty() {
                out.push(' ');
            }
            sp = false;
            out.push(c);
        }
    }
    out.trim_end().to_string()
}

/// GOAL outcome 2 (restored), headless: the program typed, RUN prints 1/4/9,
/// LIST shows the three lines, and `*BYE` leaves the emulator back at the
/// host shell — exit 0, no CP/M `A>` anywhere, the run's last word the
/// `*BYE` echo on a clean line.
#[test]
fn basic_headless_program_run_list_and_bye() {
    let dir = scratch("opencode-basic-m2");
    let k = dir.join("keys");
    std::fs::write(
        &k,
        "100 10 FOR I=1 TO 3\n100 \n100 20 PRINT I*I\n100 \n100 30 NEXT\n100 \n\
         100 RUN\n100 \n100 LIST\n100 \n100 *BYE\n100 \n",
    )
    .unwrap();
    let (rc, out, err) = i8080(&["basic", "--headless", "--keys", k.to_str().unwrap()]);
    assert_eq!(
        rc, 0,
        "basic must exit 0 (GOAL outcome 2); stderr: {err}\nstdout: {out}"
    );
    // Sign-on: the REFERENCES.md strings (src/MAIN.Z80 VERMSG/NOTICE).
    assert!(
        out.contains("BBC BASIC (Z80) Version 5.00"),
        "no sign-on (GOAL outcome 2): {out}"
    );
    assert!(
        out.contains("(C) Copyright R.T.Russell 2025"),
        "no copyright line (GOAL outcome 2): {out}"
    );
    // BBC BASIC's console is CRLF-terminated; judge lines, not bytes.
    let lines: Vec<String> = out
        .lines()
        .map(|l| l.trim_end_matches('\r').to_string())
        .collect();
    assert!(
        lines.iter().any(|l| l.starts_with('>')),
        "no '>' prompt (GOAL outcome 2 — the prompt echoes at the start of the typed lines): {out}"
    );
    // RUN prints three lines ending in 1, 4 and 9 (GOAL's wording).
    for v in ['1', '4', '9'] {
        assert!(
            lines.iter().any(|l| l.ends_with(v)),
            "RUN output has no line ending in '{v}' (GOAL outcome 2): {out}"
        );
    }
    // LIST shows the three program lines (the section between the typed LIST
    // and the typed *BYE, modulo BASIC's re-indentation).
    let start = lines
        .iter()
        .position(|l| l.trim_end() == ">LIST")
        .expect("no '>LIST' echo");
    let end = lines[start..]
        .iter()
        .position(|l| l.contains("*BYE"))
        .map(|i| start + i)
        .expect("no '*BYE' echo");
    let listed: Vec<String> = lines[start + 1..end].iter().map(|l| squeezed(l)).collect();
    for prog in ["10 FOR I=1 TO 3", "20 PRINT I*I", "30 NEXT"] {
        assert!(
            listed.iter().any(|l| l == prog),
            "LIST does not show '{prog}' (GOAL outcome 2); listed: {listed:?}"
        );
    }
    // T4 / GOAL outcome 2 as restored (552d9cb): `*BYE` leaves the emulator
    // back at the host shell — the warm boot ends the session, so CP/M's
    // `A>` never appears, and the run ends on the exit command's echo on a
    // clean line.
    assert!(
        !out.contains("A>"),
        "*BYE left the guest at CP/M's 'A>' instead of the host shell (T4): {out}"
    );
    let last = lines
        .iter()
        .rev()
        .find(|l| !l.trim().is_empty())
        .expect("empty output");
    assert!(
        squeezed(last).ends_with("*BYE"),
        "the run must end on the '*BYE' echo on a clean line (GOAL outcome 2): {out}"
    );
    assert!(
        !out.contains("Mistake"),
        "the exit command must be accepted, not a Mistake: {out}"
    );
    assert!(
        !out.contains("panic"),
        "a panic is never the answer (GOAL): {out}"
    );
}
