//! The Castaway loading-screen fix item: the text-block front-end must show
//! the loading picture (and the game) within a few seconds of
//! `i8080 spectrum castawy.tap` — a person must never stare at a dead, empty
//! screen while the loader runs. Proof: a 12 s pty capture of the real tty
//! session (tools/tty_ptycap.py replays the stream into the final cell grid,
//! Ctrl-] at the end) holds block glyphs — the item check's `[▀▄█]` needle —
//! on the screen at 12 s. On the pre-fix code the tape run is real-time
//! paced and the screen is still the loader's blank clear at 12 s (the
//! loading art only appears ~frame 1400 = 28 s), so this is red there.
//! The fixture is fetched per the sp04/sp-cast-load checks (never committed);
//! a CI without it skips.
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

#[test]
fn tty_castaway_shows_blocks_within_12s() {
    let Some(tap) = tap_path() else {
        eprintln!("skip: fixture missing");
        return;
    };
    let out =
        std::env::temp_dir().join(format!("sp-tty-cast-load-grid.txt-{}", std::process::id()));
    let st = Command::new("python3")
        .arg(env!("CARGO_MANIFEST_DIR").to_string() + "/../tools/tty_ptycap.py")
        .arg("12")
        .arg(&out)
        .arg(env!("CARGO_BIN_EXE_i8080"))
        .arg("spectrum")
        .arg(&tap)
        .env("TERM", "xterm-256color")
        .status()
        .expect("run tools/tty_ptycap.py");
    assert!(st.success(), "tty_ptycap drive failed: {st}");
    let grid = std::fs::read_to_string(&out).expect("read the replayed grid");
    assert!(
        grid.contains('\u{2580}') || grid.contains('\u{2584}') || grid.contains('\u{2588}'),
        "no block glyphs (▀▄█) on the tty screen 12 s into the Castaway tape \
         run — the loading screen never appeared; grid head:\n{}",
        grid.lines().take(15).collect::<Vec<_>>().join("\n")
    );
}
