//! Build script (M9): assemble every `../games/*.asm` with the project's
//! own assembler (i8080-asm) into OUT_DIR, producing `games/<name>.bin`.
//! The machine code is build output — never committed (GOAL.md
//! Conventions; `checks/m09.sh` measures exactly this).
//!
//! Games are bare-metal ROM images for the Space Invaders machine,
//! assembled at base 0000h; each source's own ORG directive governs the
//! layout (games/invaders.asm starts with `ORG 0000H`).

use std::path::{Path, PathBuf};

fn main() {
    let games = Path::new("../games");
    println!("cargo:rerun-if-changed=../games");
    let Ok(entries) = std::fs::read_dir(games) else {
        return; // no games/ directory: nothing to build
    };
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("asm") {
            continue;
        }
        // One rerun line per source so edits (not just additions) rebuild.
        println!(
            "cargo:rerun-if-changed={}",
            path.display().to_string().replace('\\', "/")
        );
        let name = path
            .file_stem()
            .expect("file stem")
            .to_string_lossy()
            .into_owned();
        let bin = out.join(format!("{name}.bin"));
        let source = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
        // A broken game source must fail the build loudly, not silently
        // ship a stale or missing .bin.
        let bytes = i8080_asm::assemble(&source, 0x0000)
            .unwrap_or_else(|e| panic!("{}: line {}: {}", path.display(), e.line, e.msg));
        std::fs::write(&bin, &bytes)
            .unwrap_or_else(|e| panic!("cannot write {}: {e}", bin.display()));
        // Also next to the source as games/<name>.bin: the bare game list
        // and `i8080 play games/<name>.bin` resolve from the repo root.
        // Still build output — games/*.bin is gitignored, never committed.
        let beside = games.join(format!("{name}.bin"));
        std::fs::write(&beside, &bytes)
            .unwrap_or_else(|e| panic!("cannot write {}: {e}", beside.display()));
    }
}
