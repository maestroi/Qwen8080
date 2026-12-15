//! M4: the hard disk cross-checked against cpmtools — the independent
//! reader (`cpmls -f z80pack-hd` on the 4 MB image, `cpmls -f ibm-3740` on
//! the 8" image) lists exactly the same files as `i8080 disk ls`.
//!
//! Ground truth: cpmtools (REFERENCES.md), the expected file set derived
//! from the committed reference tools in cpm/tools/ — never this project's
//! own parser. cpmls prints a "N:" user header per user and lowercases
//! names by default; `disk ls` prints NAME.EXT as stored — the comparison
//! folds case and drops the headers, the way GOAL's "exactly the same
//! files" reads. Skipped (with a note) when cpmtools is not on PATH; CI
//! installs it (M7).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

const TOOLS_DIR: &str = "../cpm/tools";

fn i8080(args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_i8080"))
        .args(args)
        .output()
        .expect("failed to run the i8080 binary");
    assert!(
        out.status.success(),
        "i8080 {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// The expected file set: the committed DRI tools in cpm/tools/, the
/// reference the images carry — lowercased, NAME.EXT.
fn expected_tools() -> BTreeSet<String> {
    let mut set = BTreeSet::new();
    for entry in std::fs::read_dir(TOOLS_DIR).expect("read cpm/tools") {
        let name = entry.expect("dir entry").file_name().into_string().unwrap();
        if name.to_ascii_uppercase().ends_with(".COM") {
            set.insert(name.to_ascii_lowercase());
        }
    }
    assert_eq!(set.len(), 9, "cpm/tools should carry the nine DRI tools");
    set
}

/// cpmls's file list: drop the "N:" user headers and blank lines, fold
/// case — the same normalization checks/sw04.sh compares with.
fn cpmls_files(format: &str, img: &Path) -> BTreeSet<String> {
    let out = Command::new("cpmls")
        .args(["-f", format, &img.to_string_lossy()])
        .output()
        .expect("run cpmls");
    assert!(
        out.status.success(),
        "cpmls -f {format} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        // drop the "N:" user headers (digits + colon — never a CP/M name)
        .filter(|l| !(l.ends_with(':') && l[..l.len() - 1].chars().all(|c| c.is_ascii_digit())))
        .map(|l| l.to_ascii_lowercase())
        .collect()
}

/// `disk ls`'s list, case-folded.
fn ls_files(img: &Path) -> BTreeSet<String> {
    i8080(&["disk", "ls", &img.to_string_lossy()])
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| l.to_ascii_lowercase())
        .collect()
}

fn parity(kind: &str, args: &[&str], tag: &str) {
    if which_cpmls().is_none() {
        eprintln!("m4_cpmls: cpmls not on PATH — skipped (CI installs cpmtools)");
        return;
    }
    let dir = std::env::temp_dir().join(format!("i8080-m4cpmls-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    let img = dir.join("work.img");
    let mut mk = vec!["mkdisk"];
    mk.extend_from_slice(args);
    mk.push(img.to_str().expect("utf8 path"));
    i8080(&mk);
    if std::env::var_os("M4_CORRUPT").is_some() {
        // probe hook: wipe the directory half of the image
        let mut b = std::fs::read(&img).unwrap();
        let n = 32_768.min(b.len());
        b[..n].fill(0);
        std::fs::write(&img, b).unwrap();
    }

    let want = expected_tools();
    let by_cpmls = cpmls_files(kind, &img);
    assert_eq!(
        by_cpmls, want,
        "cpmls -f {kind} lists a different file set than the reference tools"
    );
    let by_ls = ls_files(&img);
    assert_eq!(
        by_ls, want,
        "disk ls lists a different file set than cpmls -f {kind} (GOAL: exactly the same files)"
    );
    std::fs::remove_dir_all(&dir).ok();
}

fn which_cpmls() -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths)
            .map(|p| p.join("cpmls"))
            .find(|p| p.is_file())
    })
}

#[test]
fn cpmls_parity_hd() {
    parity("z80pack-hd", &["--hd"], "hd");
}

#[test]
fn cpmls_parity_floppy8() {
    parity("ibm-3740", &["--force"], "f8");
}
