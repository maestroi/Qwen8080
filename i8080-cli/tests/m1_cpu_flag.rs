//! New-plan M1: the `--cpu` flag is live from the command line to the
//! screen. `--help` names `--cpu` with its two values `8080` and `z80`;
//! an unknown value gives a one-line error naming both values and exit 1
//! (the cpu error wins over the file checks — the M1 check feeds it a
//! non-.COM file); and the core-selection path is live end to end —
//! `cpm --cpu z80 <TST8080.COM>` runs the reference test ROM from i8080-cli's
//! parser into i8080-core's CPU. The Z80 core starts as the 8080 step loop,
//! so 8080 code runs unchanged (Z80-only execution arrives in M3–M7); the
//! verdict `CPU IS OPERATIONAL` is TST8080's documented reference output
//! (GOAL.md / the test ROM's own listing), not a golden of our output.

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

/// One line naming `8080` before `z80` (the M1 check's `grep -Eq '8080.*z80'`).
fn names_both_values(text: &str) -> bool {
    text.lines().any(|l| match (l.find("8080"), l.find("z80")) {
        (Some(a), Some(b)) => a < b,
        _ => false,
    })
}

#[test]
fn help_names_the_cpu_flag_and_both_values() {
    let (rc, out, _err) = i8080(&["--help"]);
    assert_eq!(rc, 0, "--help must exit 0");
    assert!(out.contains("--cpu"), "--help must name --cpu: {out}");
    assert!(
        names_both_values(&out),
        "one --help line must name 8080 before z80: {out}"
    );
}

#[test]
fn unknown_cpu_value_is_one_line_error_exit_1() {
    // The M1 check's exact shape: an unknown value with a non-.COM file —
    // the cpu error must win, be exactly one line, and name both values.
    let readme = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("README.md");
    let (rc, out, err) = i8080(&["cpm", "--cpu", "ppc", readme.to_str().unwrap()]);
    assert_eq!(rc, 1, "unknown --cpu must exit 1 (stdout: {out})");
    let combined = format!("{out}{err}");
    assert_eq!(
        combined.lines().count(),
        1,
        "exactly one line of output, got: {combined:?}"
    );
    assert!(
        combined.contains("8080") && combined.contains("z80"),
        "the error must name both values: {combined}"
    );
    assert!(
        names_both_values(&combined),
        "one line must name 8080 before z80: {combined}"
    );
}

fn tst8080() -> Option<PathBuf> {
    let tst = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("fixtures")
        .join("TST8080.COM");
    if tst.exists() {
        Some(tst)
    } else {
        eprintln!("skip: fixtures/TST8080.COM not fetched (see REFERENCES.md)");
        None
    }
}

#[test]
fn z80_core_runs_tst8080_end_to_end() {
    // The core-selection path: parser -> i8080-core's Z80 CPU -> the
    // reference ROM runs end to end (exit 0). TST8080 is an 8080
    // diagnostic: it branches on the 8080's parity-after-arithmetic P/V.
    // M7 gave the Z80 core the real Z80 flag semantics (P/V = signed
    // overflow after arithmetic, N/X/Y real), so TST8080's parity checks
    // diverge and it reaches its failure handler — exactly what real Z80
    // hardware does. The 8080-operational verdict is asserted by
    // explicit_8080_cpu_runs_tst8080 (8080 mode unchanged).
    let Some(tst) = tst8080() else { return };
    let (rc, out, err) = i8080(&["cpm", "--cpu", "z80", tst.to_str().unwrap()]);
    assert_eq!(rc, 0, "cpm --cpu z80 must exit 0; stderr: {err}");
    assert!(
        out.contains("CPU HAS FAILED"),
        "the Z80 core's real flag semantics must diverge from TST8080's \
         8080 parity model; stdout: {out}"
    );
}

#[test]
fn explicit_8080_cpu_runs_tst8080() {
    // `--cpu 8080` is the default core named explicitly; same verdict.
    let Some(tst) = tst8080() else { return };
    let (rc, out, err) = i8080(&["cpm", "--cpu", "8080", tst.to_str().unwrap()]);
    assert_eq!(rc, 0, "cpm --cpu 8080 must exit 0; stderr: {err}");
    assert!(
        out.contains("CPU IS OPERATIONAL"),
        "TST8080 did not print its reference verdict; stdout: {out}"
    );
}
