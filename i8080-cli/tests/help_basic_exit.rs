//! Fix: `--help`'s basic line must name the exit command the unmodified ROM
//! actually answers. Ground truth (real terminal + headless, 2026-12-15):
//! bare `BYE` prints "Mistake" and traps the session at `>`; the exit is the
//! OSCLI `*BYE` (warm boot → clean `A>`). The basic line must say `*BYE` and
//! mention `Ctrl-]` as the always-available escape.

use std::process::Command;

fn i8080(args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_i8080"))
        .args(args)
        .output()
        .expect("failed to run the i8080 binary");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// The basic line's description (the line(s) under `basic [--headless ...]`).
fn basic_lines(help: &str) -> Vec<String> {
    let lines: Vec<&str> = help.lines().collect();
    let mut out = Vec::new();
    let mut in_basic = false;
    for l in lines {
        if l.trim_start().starts_with("basic ") {
            in_basic = true;
            continue;
        }
        if in_basic {
            if l.starts_with(' ') && !l.trim().is_empty() {
                out.push(l.to_string());
            } else {
                break;
            }
        }
    }
    out
}

#[test]
fn help_basic_line_names_the_real_exit_command() {
    let (ok, stdout, _stderr) = i8080(&["--help"]);
    assert!(ok, "--help must exit 0");
    let lines = basic_lines(&stdout);
    assert!(!lines.is_empty(), "no basic line in --help: {stdout}");
    let joined = lines.join("\n");
    assert!(
        joined.contains("*BYE"),
        "the basic line must name the real exit `*BYE` (bare `BYE` answers \"Mistake\"): {joined}"
    );
    assert!(
        joined.contains("Ctrl-]"),
        "the basic line must mention `Ctrl-]` as the always-available escape: {joined}"
    );
}

/// T4 / GOAL outcome 2 as restored (552d9cb): `*BYE` leaves the emulator
/// back at the host shell — the help line must not offer CP/M (`A>`) as the
/// exit's destination. Red on the old line "*BYE exits to CP/M".
#[test]
fn help_basic_line_does_not_offer_cpm_as_the_exit_destination() {
    let (ok, stdout, _stderr) = i8080(&["--help"]);
    assert!(ok, "--help must exit 0");
    let joined = basic_lines(&stdout).join("\n");
    assert!(
        !joined.contains("CP/M"),
        "the basic line must not offer CP/M as the exit's destination (*BYE leaves the emulator back at the shell, GOAL outcome 2 restored): {joined}"
    );
}

#[test]
fn help_basic_line_does_not_offer_bare_bye_as_the_exit() {
    let (ok, stdout, _stderr) = i8080(&["--help"]);
    assert!(ok, "--help must exit 0");
    let joined = basic_lines(&stdout).join("\n");
    // Any "BYE returns/exits" claim without the star is the trap wording.
    for line in joined.lines() {
        for word in line.split_whitespace() {
            assert!(
                word != "BYE" && word != "BYE," && word != "BYE;",
                "bare `BYE` must not be offered as the exit: {line}"
            );
        }
    }
}
