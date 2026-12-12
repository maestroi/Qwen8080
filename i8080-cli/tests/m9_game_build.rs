//! M9: `games/invaders.asm` must be committed, must assemble with the
//! project's own assembler, and i8080-cli's build.rs must produce its
//! `.bin` under `target/*/build/` — the machine code is never committed
//! (GOAL.md Conventions; `checks/m09.sh` measures the same contract).
//!
//! Ground truth here is the committed source itself: the build's output
//! must equal a fresh `i8080_asm::assemble` of `games/invaders.asm`, so
//! a stale, missing or corrupted `.bin` fails even when the source is
//! right. No fixtures needed.

use i8080_asm::assemble;
use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crate dir sits in the repo")
        .to_path_buf()
}

fn game_source() -> String {
    let path = repo_root().join("games").join("invaders.asm");
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("games/invaders.asm must be committed: {e}"))
}

/// Fresh assembly of the committed source — the reference every built
/// .bin is compared against.
fn expected_bytes() -> Vec<u8> {
    let src = game_source();
    assemble(&src, 0x0000).unwrap_or_else(|e| {
        panic!(
            "games/invaders.asm must assemble with i8080-asm: line {}: {}",
            e.line, e.msg
        )
    })
}

/// Every `invaders.bin` the build has produced under `target/<profile>/
/// build/.../out/` (the build-dir layout differs across cargo versions —
/// `build/<pkg>-<hash>/out` and `build/<pkg>/<hash>/out` both occur —
/// so walk, bounded in depth).
fn built_bins() -> Vec<PathBuf> {
    let mut out = Vec::new();
    let target = repo_root().join("target");
    let Ok(profiles) = std::fs::read_dir(&target) else {
        return out;
    };
    for profile in profiles.flatten() {
        collect_bins(&profile.path().join("build"), 0, &mut out);
    }
    out
}

fn collect_bins(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 4 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        if path.file_name().is_some_and(|n| n == "out") {
            let bin = path.join("invaders.bin");
            if bin.is_file() {
                out.push(bin);
            }
        }
        collect_bins(&path, depth + 1, out);
    }
}

#[test]
fn game_source_assembles_to_nonempty_machine_code() {
    let bytes = expected_bytes();
    assert!(
        !bytes.is_empty(),
        "games/invaders.asm must assemble to non-empty machine code"
    );
    // The game is a bare-metal ROM program on the Space Invaders
    // machine: it starts at 0000h with a jump over the reset/RST slots.
    assert_eq!(bytes[0], 0xC3, "byte 0000h must be JMP (reset vector)");
}

#[test]
fn build_rs_produced_invaders_bin_matching_the_source() {
    let expected = expected_bytes();
    let mut bins = built_bins();
    assert!(
        !bins.is_empty(),
        "cargo build must run i8080-cli's build.rs and produce \
         target/*/build/.../out/invaders.bin"
    );
    // The most recently written bin is the one the current build
    // produced: cargo leaves stale build directories behind, and a
    // stale correct bin must not mask a broken build.rs.
    bins.sort_by_key(|p| {
        std::fs::metadata(p)
            .and_then(|m| m.modified())
            .unwrap_or(std::time::SystemTime::UNIX_EPOCH)
    });
    let latest = bins.last().expect("at least one bin");
    let got = std::fs::read(latest).unwrap_or_default();
    assert!(
        got == expected,
        "the most recent built bin {} ({} bytes) does not equal a \
         fresh assembly of games/invaders.asm ({} bytes) — build.rs \
         output is stale or wrong",
        latest.display(),
        got.len(),
        expected.len()
    );
}

#[test]
fn no_game_bin_is_committed() {
    // Machine code is never committed: no .bin may be tracked by git.
    let out = std::process::Command::new("git")
        .args(["ls-files"])
        .current_dir(repo_root())
        .output()
        .expect("git ls-files must run");
    assert!(out.status.success(), "git ls-files failed");
    let tracked: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|f| f.ends_with(".bin"))
        .map(String::from)
        .collect();
    assert!(
        tracked.is_empty(),
        "machine code must never be committed, tracked: {tracked:?}"
    );
}
