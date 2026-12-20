//! M14 "Done state" gate test (Z80 goal GOAL.md "Done means", PLAN M14;
//! the shell gate `./checks/z08.sh` re-proves the same state): the repo
//! state itself is the subject —
//! - CI on push and pull request runs build/tests/clippy/fmt (./verify.sh),
//!   downloads ZEXDOC.COM and ZEXALL.COM from their source URLs (the
//!   REFERENCES.md URLs, not committed files) and runs GOAL outcomes 1-5
//!   headless on `--cpu z80`;
//! - a `v*` tag builds the linux x86_64 binary and publishes a GitHub
//!   Release with the CHANGELOG section as notes, the tag matching the
//!   Cargo.toml version;
//! - README gains a Z80 section (`--cpu z80` and where to download
//!   ZEXDOC/ZEXALL — the URLs, not the files);
//! - the version has moved to the next minor (0.5.0, re-pinned at the
//!   Spectrum goal's release) and CHANGELOG.md has its `## [0.5.0]`
//!   section (the release-notes source).
//!
//! Expected values are GOAL.md's and REFERENCES.md's own, not this repo's
//! output.

use std::fs;
use std::path::PathBuf;

fn repo_file(rel: &str) -> String {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(rel);
    fs::read_to_string(&p).unwrap_or_else(|e| panic!("cannot read {}: {e}", p.display()))
}

/// 0.3.0 (the released version) -> next minor, per GOAL "Done means".
/// Re-pinned at the Z80-software goal's M7 (0.4.0), then again at the
/// Spectrum goal's release: its "Done means" moves the version to the
/// next minor again (0.5.0), superseding the 0.4.0 pin.
const NEXT_MINOR: &str = "0.5.0";
/// ZEXDOC.COM / ZEXALL.COM source URLs, verbatim from REFERENCES.md (the
/// URLs are what CI and the README must name; the .COM files are never
/// committed — GOAL Constraints).
const ZEXDOC_URL: &str =
    "https://raw.githubusercontent.com/anotherlin/z80emu/master/testfiles/zexdoc.com";
const ZEXALL_URL: &str =
    "https://raw.githubusercontent.com/anotherlin/z80emu/master/testfiles/zexall.com";

#[test]
fn version_and_changelog_move_to_next_minor() {
    let toml = repo_file("Cargo.toml");
    let ver = toml
        .lines()
        .find_map(|l| {
            l.strip_prefix("version = \"")
                .and_then(|r| r.strip_suffix('"'))
        })
        .unwrap_or_else(|| panic!("no workspace version in Cargo.toml"));
    assert_eq!(ver, NEXT_MINOR, "Cargo.toml version must be {NEXT_MINOR}");

    let ch = repo_file("CHANGELOG.md");
    assert!(
        ch.lines()
            .any(|l| l.starts_with(&format!("## [{NEXT_MINOR}]"))),
        "CHANGELOG.md has no '## [{NEXT_MINOR}]' section (release notes source)"
    );
}

#[test]
fn ci_downloads_zexdoc_zexall_and_runs_outcomes_1_to_5_headless() {
    let ci = repo_file(".github/workflows/ci.yml");
    // push and pull request trigger the workflow.
    assert!(ci.contains("push:"), "ci.yml has no push trigger");
    assert!(
        ci.contains("pull_request:"),
        "ci.yml has no pull_request trigger"
    );
    // build, tests, clippy, fmt via the repo gate.
    assert!(ci.contains("verify.sh"), "ci.yml does not run ./verify.sh");
    // ZEXDOC.COM and ZEXALL.COM are downloaded from their source URLs.
    assert!(
        ci.contains(ZEXDOC_URL),
        "ci.yml does not download ZEXDOC.COM from {ZEXDOC_URL}"
    );
    assert!(
        ci.contains(ZEXALL_URL),
        "ci.yml does not download ZEXALL.COM from {ZEXALL_URL}"
    );
    // the outcomes run headless on the Z80.
    assert!(ci.contains("--cpu z80"), "ci.yml does not run on --cpu z80");
    assert!(
        ci.contains("--headless"),
        "ci.yml does not run the outcomes headless"
    );
    // outcome 2/3 verdicts (GOAL): the exerciser banner and its end line.
    assert!(
        ci.contains("Z80 instruction exerciser"),
        "ci.yml does not prove the exerciser banner (outcome 2/3)"
    );
    assert!(
        ci.contains("Tests complete"),
        "ci.yml does not prove 'Tests complete' (outcome 2/3)"
    );
    // outcome 4: the programs run from the A> prompt of a booted image.
    assert!(
        ci.contains("disk put"),
        "ci.yml does not put the exercisers on a disk (outcome 4)"
    );
    assert!(
        ci.contains("boot --cpu z80 --headless"),
        "ci.yml does not boot --cpu z80 headless (outcome 4)"
    );
    // outcome 5 (negative): the 8080 must NOT run ZEXDOC to completion —
    // the workflow judges the default-cpu run against the 67-OK rule.
    assert!(
        ci.contains("67"),
        "ci.yml does not judge the 8080 run against the 67-OK rule (outcome 5)"
    );
}

#[test]
fn release_publishes_linux_x86_64_with_changelog_notes() {
    let rel = repo_file(".github/workflows/release.yml");
    assert!(rel.contains("\"v*\""), "release.yml is not on v* tags");
    assert!(rel.contains("linux"), "release.yml is not linux");
    assert!(rel.contains("x86_64"), "release.yml is not x86_64");
    // tag must match the Cargo.toml version.
    assert!(
        rel.contains("does not match Cargo.toml version"),
        "release.yml does not enforce tag == Cargo.toml version"
    );
    // CHANGELOG section as the release notes.
    assert!(
        rel.contains("CHANGELOG.md") && rel.contains("notes-file"),
        "release.yml does not use the CHANGELOG section as notes"
    );
}

#[test]
fn readme_has_the_z80_section() {
    let readme = repo_file("README.md");
    assert!(
        readme.contains("--cpu z80"),
        "README has no Z80 section (--cpu z80)"
    );
    // where to download ZEXDOC/ZEXALL — the URLs, not the files.
    assert!(
        readme.contains(ZEXDOC_URL),
        "README does not name the ZEXDOC download URL"
    );
    assert!(
        readme.contains(ZEXALL_URL),
        "README does not name the ZEXALL download URL"
    );
    // a Z80 heading, and booting on the Z80 as an instruction, not a stray word.
    assert!(
        readme
            .lines()
            .any(|l| l.starts_with('#') && l.contains("Z80")),
        "README has no Z80 section heading"
    );
    assert!(
        readme
            .lines()
            .any(|l| l.contains("boot") && l.contains("--cpu z80")),
        "README has no 'boot --cpu z80' instruction"
    );
}
