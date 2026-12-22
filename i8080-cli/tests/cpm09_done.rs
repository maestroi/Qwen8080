//! M9 "Done" gate test (GOAL.md "Done means", ACCEPTANCE.md M9): the repo
//! state itself is the subject — CI on push/PR builds, tests, clippy and fmt,
//! downloads the four CPU test programs and boots a fresh image headless to
//! `A>` proving outcomes 3–6; a `v*` tag publishes the linux x86_64 binary
//! with the CHANGELOG section as notes and the tag matches Cargo.toml; the
//! README gains a CP/M section (make a disk, boot, keys Ctrl-C / Backspace /
//! Ctrl-], file transfer in and out); version + CHANGELOG move to the next
//! minor version. Expected values are GOAL.md's own, not this repo's output.
//! (The shell gate `./checks/cpm09.sh` re-proves the headless boot live.)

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
fn ci_runs_gate_and_four_tests_and_boots_fresh_image_headless() {
    let ci = repo_file(".github/workflows/ci.yml");
    // push and pull request trigger the workflow.
    assert!(ci.contains("push:"), "ci.yml has no push trigger");
    assert!(
        ci.contains("pull_request:"),
        "ci.yml has no pull_request trigger"
    );
    // build, tests, clippy, fmt via the repo gate.
    assert!(ci.contains("verify.sh"), "ci.yml does not run ./verify.sh");
    // the four CPU test programs are downloaded and run.
    for t in ["TST8080", "8080EXM", "CPUTEST", "8080PRE"] {
        assert!(ci.contains(t), "ci.yml does not run {t}");
    }
    // boots a fresh image headless to A> and proves the outcomes:
    // sign-on + A> (outcome 3), TST8080 from the prompt (outcome 4),
    // CP/M's own tools (outcome 5), ED write survives + disk get (outcome 6).
    assert!(
        ci.contains("mkdisk"),
        "ci.yml does not mkdisk a fresh image"
    );
    assert!(
        ci.contains("boot --headless"),
        "ci.yml does not boot headless"
    );
    assert!(
        ci.contains("64K CP/M 2.2"),
        "ci.yml does not prove the sign-on"
    );
    assert!(
        ci.contains("CPU IS OPERATIONAL"),
        "ci.yml does not prove TST8080 from the prompt"
    );
    assert!(
        ci.contains("disk get"),
        "ci.yml does not prove outcome 6 (disk get)"
    );
}

#[test]
fn release_publishes_linux_x86_64_with_changelog_notes() {
    let rel = repo_file(".github/workflows/release.yml");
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
fn readme_has_the_cpm_section() {
    let readme = repo_file("README.md");
    for want in [
        "mkdisk",
        "boot",
        "cpm.img",
        "Ctrl-C",
        "Backspace",
        "Ctrl-]",
        "disk put",
        "disk get",
    ] {
        assert!(
            readme.contains(want),
            "README has no CP/M documentation mentioning {want:?}"
        );
    }
    // make a disk and boot must be instructions, not stray words.
    assert!(
        readme
            .lines()
            .any(|l| l.contains("boot") && l.contains("cpm.img")),
        "README has no 'boot ... cpm.img' instruction"
    );
}
