//! Dump .continue-entry states for the z80full.tape run (scratch
//! diagnostic for the M3b-r2 full-only failures; not a gate).
use i8080_cli::spectrum::{run_tape_machine_hooked, TapeTuning};
use std::path::PathBuf;

#[test]
fn dump_continue_entries() {
    let tape = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../fixtures/z80test/z80test-1.2a/z80full.tap");
    if !tape.exists() {
        eprintln!("skip: fixture not fetched");
        return;
    }
    let rom = include_bytes!("../../roms/48.rom");
    let out = std::env::var("Z80FULL_DUMP").unwrap_or_else(|_| "/tmp/opencode/dump.txt".into());
    let mut prev_pc = 0u16;
    let mut f = std::fs::File::create(&out).unwrap();
    use std::io::Write;
    let mut hook = |m: &mut i8080_cli::spectrum::SpectrumMachine, _t: u64| {
        let pc = m.cpu.pc();
        if pc == 0x8333 && prev_pc != 0x8333 {
            let s = m.cpu.get_state();
            let mut line = format!(
                "a={:02x} f={:02x} bc={:04x} de={:04x} hl={:04x} ix={:04x} iy={:04x} sp={:04x} data=",
                s.a,
                s.f,
                (s.b as u16) << 8 | s.c as u16,
                (s.d as u16) << 8 | s.e as u16,
                (s.h as u16) << 8 | s.l as u16,
                s.ix,
                s.iy,
                s.sp
            );
            for a in 0x8800..0x8810 {
                line.push_str(&format!("{:02x} ", m.bus.peek(a)));
            }
            let _ = writeln!(f, "{line}");
        }
        prev_pc = pc;
    };
    let _ = run_tape_machine_hooked(
        rom,
        20000,
        &tape,
        &TapeTuning::default(),
        None,
        Some(&mut hook),
    );
}
