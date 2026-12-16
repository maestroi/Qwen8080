//! M2a: `i8080 basic` — BBC BASIC (Z80) at once, the way the Z80 home
//! computers started in BASIC (GOAL.md outcome 1). The unmodified 18944-byte
//! BBCBASIC.COM (REFERENCES.md: rtrussell/BBCZ80 bin/cpm, licence in
//! LICENSES.md) is embedded here with `include_bytes!` and committed
//! unchanged; the machine is the M4 boot machine on the Z80 core with a
//! blank CP/M system image in RAM (no image: saved programs are lost on
//! exit), the program loaded at 0100h like the CCP would load it. The exit
//! command is `*BYE` — in the unmodified v5.00 COM, BYE is an OSCLI (`*`)
//! command, not a BASIC keyword (BBCZ80 src/CMOS.Z80's COMDS maps 'BY'+'E'
//! to the DIST BYE entry: REBOOT = RST 0 -> the CP/M warm boot); bare `BYE`
//! answers "Mistake". The warm boot ends the session (T4 / GOAL outcome 2 as
//! restored in 552d9cb: `*BYE` leaves the emulator back at the host shell —
//! `BootBus::wboot_exit`; the embedded CP/M is an implementation detail, so
//! its `A>` prompt never comes up). The headless run ends when the keys are
//! exhausted and the guest has been idle at its prompt for a sustained stretch
//! (BootBus `blocked`), or at the warm boot; typed-line execution and the
//! exit are M2/sw02's check.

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
    // M3a: the CCP init's disk reset (BDOS fn 13) — a directly-entered
    // program never runs it, and every BDOS disk op needs the per-disk
    // state it fills (sectpt included; without it BBC BASIC's SAVE spins
    // in seek's zero-stride track loop).
    m.init_bdos_disk()?;
    // BBC BASIC reads the keyboard by polling status (INKEY: BDOS fn 6),
    // so the keys schedule feeds on status polls too (the boot sessions
    // keep the T2 rule — this flag is the `basic` machine's only).
    m.bus.feed_on_status = true;
    // T4 / GOAL outcome 2 as restored (552d9cb): the guest's warm boot (the
    // DIST BYE entry, REBOOT = RST 0) ends the session — `*BYE` leaves the
    // emulator back at the host shell, the embedded CP/M never reloads to
    // its `A>` (BootBus::wboot_exit; `boot`'s ^C warm boot keeps its second
    // `A>`, cpm04).
    m.bus.wboot_exit = true;
    m.load_com(BBCBASIC)?;
    m.enter_program();
    Ok(m)
}
