//! Fix: `i8080 --help` names the no-argument mode (the full-screen game
//! list) and the game keys, so a person who reads --help first learns the
//! game exists and how to play it.
//!
//! Ground truth: GOAL.md/M10 document the bare-`i8080` full-screen list and
//! the in-game status line `C coin  1 start  ←/→ or A/D move  Space fire
//! P pause  Esc back/quit`; the help must name both, matching the item's
//! check patterns (`game list|no arguments|interactive` and
//! `coin|start|fire|pause`).

use std::process::Command;

fn help() -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_i8080"))
        .args(["--help"])
        .output()
        .expect("failed to run the i8080 binary");
    (
        out.status.success(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

#[test]
fn help_names_the_no_argument_game_list_mode() {
    let (ok, text) = help();
    assert!(ok, "--help must exit 0");
    // The item check's first pattern, case-insensitive.
    let lower = text.to_lowercase();
    assert!(
        lower.contains("game list")
            || lower.contains("no arguments")
            || lower.contains("interactive"),
        "--help must name the no-argument mode (the full-screen game list): {text}"
    );
}

#[test]
fn help_names_the_game_keys() {
    let (ok, text) = help();
    assert!(ok, "--help must exit 0");
    let lower = text.to_lowercase();
    for key in ["coin", "start", "fire", "pause"] {
        assert!(
            lower.contains(key),
            "--help must name the game key '{key}' (status line: C coin, 1 start, Space fire, P pause): {text}"
        );
    }
}
