//! M6 counter clause (GOAL.md success criteria #1/#2): the runner's
//! instruction/cycle counters must report exactly the counts GOAL.md takes
//! from the superzazu/8080 reference trace:
//!
//! - TST8080.COM: 651 instructions in 4924 cycles
//! - 8080PRE.COM: 1061 instructions in 7817 cycles
//!
//! The reference .COM files live in the gitignored `fixtures/` dir (the
//! loop/CI fetch them from the REFERENCES.md URLs, as `checks/m06.sh`
//! does). When a fixture is absent the test skips, so a fresh clone's
//! `./verify.sh` stays green; when present, the counts are asserted
//! exactly — a wrong counter model fails here, not by luck.

use i8080_core::{run_cpm, CpmBus, Cpu};
use std::path::PathBuf;

/// Path of a fetched fixture, if the loop/CI has fetched it.
fn fixture(name: &str) -> Option<PathBuf> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("fixtures")
        .join(name);
    path.is_file().then_some(path)
}

/// Run one .COM and return (instructions, cycles, BDOS output).
fn run(name: &str) -> Option<(u64, u64, Vec<u8>)> {
    let path = fixture(name)?;
    let code = std::fs::read(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let mut cpu = Cpu::new();
    let mut bus = CpmBus::default();
    bus.load(&code);
    let cycles = run_cpm(&mut cpu, &mut bus);
    assert_eq!(
        cycles,
        cpu.cycles(),
        "run_cpm's return must equal the CPU cycle counter"
    );
    Some((cpu.instructions(), cpu.cycles(), bus.out))
}

#[test]
fn tst8080_runs_651_instructions_in_4924_cycles() {
    match run("TST8080.COM") {
        Some((instrs, cycles, out)) => {
            let text = String::from_utf8_lossy(&out);
            assert!(
                text.contains("CPU IS OPERATIONAL"),
                "fixture must be the reference TST8080, got: {text:?}"
            );
            assert_eq!(instrs, 651, "GOAL.md: TST8080 executes 651 instructions");
            assert_eq!(cycles, 4924, "GOAL.md: TST8080 takes exactly 4924 cycles");
        }
        None => eprintln!("skip: fixtures/TST8080.COM not fetched (see REFERENCES.md)"),
    }
}

#[test]
fn eight080pre_runs_1061_instructions_in_7817_cycles() {
    match run("8080PRE.COM") {
        Some((instrs, cycles, out)) => {
            let text = String::from_utf8_lossy(&out);
            assert!(
                text.contains("8080 Preliminary tests complete"),
                "fixture must be the reference 8080PRE, got: {text:?}"
            );
            assert_eq!(instrs, 1061, "GOAL.md: 8080PRE executes 1061 instructions");
            assert_eq!(cycles, 7817, "GOAL.md: 8080PRE takes exactly 7817 cycles");
        }
        None => eprintln!("skip: fixtures/8080PRE.COM not fetched (see REFERENCES.md)"),
    }
}
