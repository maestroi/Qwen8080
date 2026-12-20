//! The QA rework of the Castaway prompt fix: the tty tape session must not
//! only show the loading picture promptly, it must stay PLAYABLE. A game's
//! input window is a machine-time window (measured headless with keys files:
//! SPACE at f3000-f8000 changes the screen, at f10000+ it does not — the
//! title has gone), and a session that races the machine at host speed for
//! the whole run leaves it hours of machine time past the window by the time
//! a person types (QA 2026-12-19: the game dead to input). The fix races only
//! while the tape is fed (every pair handed to the wire, ~f1335 here) and
//! paces real time after, so the machine is inside the window when keys land.
//! Proof: a 30 s pty session — at 20 s the screen must hold the game's picture
//! (block glyphs), then SPACE/O/P/Q at 25-28 s must change its glyphs
//! (colour-insensitive: a flashing cell's ink/paper swap would otherwise
//! mask a no-op). Red on the race-everything code (keys hit the dead
//! post-window state — glyphs identical) and on the pre-fix paced code (the
//! picture is not up at 20 s: 0 block cells).
use std::path::PathBuf;
use std::process::Command;

fn tap_path() -> Option<PathBuf> {
    let p =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fixtures/castaway/castaway/castawy.tap");
    if p.exists() {
        Some(p)
    } else {
        None
    }
}

/// The grid's glyph map (`y x glyph fg/bg` lines -> `y x glyph` lines),
/// colours dropped: a flash-phase flip is not an answer to a key.
fn glyphs(path: &str) -> Vec<String> {
    std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("read {path}: {e}"))
        .lines()
        .map(|l| {
            let mut f = l.split(' ');
            format!(
                "{} {} {}",
                f.next().unwrap(),
                f.next().unwrap(),
                f.next().unwrap()
            )
        })
        .collect()
}

#[test]
fn tty_castaway_keys_answer_after_load() {
    let Some(tap) = tap_path() else {
        eprintln!("skip: fixture missing");
        return;
    };
    let out = std::env::temp_dir().join(format!("sp-tty-cast-keys-{}", std::process::id()));
    let out_s = out.display().to_string();
    let st = Command::new("python3")
        .arg(env!("CARGO_MANIFEST_DIR").to_string() + "/../tools/tty_ptykeys.py")
        .arg("30")
        .arg("20,29")
        .arg(&out_s)
        .env("TERM", "xterm-256color")
        .env("PTYKEYS", "25:20,26:6f,27:70,28:71") // SPACE O P Q
        .arg(env!("CARGO_BIN_EXE_i8080"))
        .arg("spectrum")
        .arg(&tap)
        .status()
        .expect("run tools/tty_ptykeys.py");
    assert!(st.success(), "tty_ptykeys drive failed: {st}");
    let before = glyphs(&(out_s.clone() + ".mark0"));
    let after = glyphs(&(out_s + ".mark1"));
    let blocks = before
        .iter()
        .filter(|l| l.contains('▀') || l.contains('▄') || l.contains('█'))
        .count();
    assert!(
        blocks >= 100,
        "only {blocks} block-glyph cells on the tty screen 20 s into the \
         Castaway tape run — the loading picture/game is not up (a real-time \
         paced session is still loading at 20 s); head of grid:\n{}",
        before
            .iter()
            .take(15)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
    assert!(
        before != after,
        "the tty screen's glyphs did not answer SPACE/O/P/Q after the game \
         loaded — the game is dead to input (the race-everything pace leaves \
         the machine past the game's input window); mark0 head:\n{}\nmark1 \
         head:\n{}",
        before
            .iter()
            .take(15)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n"),
        after
            .iter()
            .take(15)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}
