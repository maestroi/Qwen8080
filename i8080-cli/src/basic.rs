//! M2a: `i8080 basic` — BBC BASIC (Z80) at once, the way the Z80 home
//! computers started in BASIC (GOAL.md outcome 1). The unmodified 18944-byte
//! BBCBASIC.COM (REFERENCES.md: rtrussell/BBCZ80 bin/cpm, licence in
//! LICENSES.md) is embedded here with `include_bytes!` and committed
//! unchanged; the machine is the M4 boot machine on the Z80 core with a
//! blank CP/M system image in RAM (no image: saved programs are lost on
//! exit), the program loaded at 0100h like the CCP would load it. `BYE`
//! is BBC BASIC's exit-to-CP/M command (BBCDIST: RST 0 -> the warm-boot
//! vector); the headless run ends when the keys are exhausted — the guest
//! then polls console status for input that will not come, and BootBus
//! counts those idles toward `blocked` (typed-line execution is M2/sw02).

use std::path::Path;

use crate::boot::BootMachine;

/// The embedded program: the unmodified reference, byte for byte (the test
/// `basic_m2a` pins it against the CRC of the REFERENCES.md download).
pub const BBCBASIC: &[u8] = include_bytes!("../bbc/BBCBASIC.COM");

/// The machine `basic` runs on: a disk image when one is given (M3's
/// SAVE/LOAD), otherwise the blank in-memory system; the embedded program
/// loaded at 0100h and the CPU entered on the Z80 core (BBC BASIC needs a
/// Z80 — BBCDIST's own check).
pub fn machine(image: Option<&Path>) -> Result<BootMachine, String> {
    let mut m = match image {
        Some(p) => BootMachine::new_with_kind(p, None, i8080_core::CpuKind::Z80)?,
        None => BootMachine::new_mem(i8080_core::CpuKind::Z80)?,
    };
    m.bus.set_bdos_vector();
    // BBC BASIC reads the keyboard by polling status (INKEY: BDOS fn 6),
    // so the keys schedule feeds on status polls too (the boot sessions
    // keep the T2 rule — this flag is the `basic` machine's only).
    m.bus.feed_on_status = true;
    m.load_com(BBCBASIC)?;
    m.enter_program();
    Ok(m)
}
