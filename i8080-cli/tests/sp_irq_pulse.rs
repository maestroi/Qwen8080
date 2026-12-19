//! M4c — the ULA's floating-bus IRQ vector is 0xFF, not 0x38 (ZEsarUX
//! ula.c:60: during INTA the ULA floats the data bus, so the CPU reads
//! 0xFF; the 21:06 handoff established it boot-safe — the game boots to
//! the title). The vector only rides IM 0/IM 2 (IM 1 always jumps to
//! 0038h). IM 2 calls to the WORD stored in the vector table at
//! (I << 8) | vector (UM0080), so the pulse is observed by storing distinct
//! handler words in the 0xFF slot (40FFh) and the 0x38 slot (4038h): with
//! I = 40h the accepted interrupt must call to the word at 40FFh — proving
//! the floating-bus vector 0xFF, not 0x38 (the old `request_irq(0x38)` in
//! `run_budget` would call the word at 4038h instead).

use i8080_cli::spectrum::{SpectrumMachine, SP48_ROM};
use i8080_core::{Bus, RegState};

/// LD A,40h / LD I,A / IM 2 / EI / HALT at 8100h: the machine's own
/// `run_budget` serves the frame interrupt once IFF1 is on.
#[test]
fn frame_irq_vectors_through_the_floating_bus_0xff() {
    let mut m = SpectrumMachine::new(SP48_ROM);
    let code = [0x3E, 0x40, 0xED, 0x47, 0xED, 0x5E, 0xFB, 0x76];
    for (i, b) in code.iter().enumerate() {
        m.bus.write(0x8100 + i as u16, *b);
    }
    // The table entry at (I << 8) | 0xFF = 40FFh holds handler 8200h; the
    // 0x38 vector's slot (4038h) holds a different handler 8300h. Each
    // handler is a self-jump, so the run parks at it: the floating-bus
    // vector (0xFF -> the word at 40FFh) parks at 8200h, the wrong vector
    // (0x38 -> the word at 4038h) would park at 8300h.
    m.bus.write(0x40FF, 0x00);
    m.bus.write(0x4100, 0x82);
    m.bus.write(0x8200, 0xC3);
    m.bus.write(0x8201, 0x00);
    m.bus.write(0x8202, 0x82);
    m.bus.write(0x4038, 0x00);
    m.bus.write(0x4039, 0x83);
    m.bus.write(0x8300, 0xC3);
    m.bus.write(0x8301, 0x00);
    m.bus.write(0x8302, 0x83);
    m.cpu.set_state(&RegState {
        pc: 0x8100,
        sp: 0x8F00,
        a: 0,
        f: 0,
        b: 0,
        c: 0,
        d: 0,
        e: 0,
        h: 0,
        l: 0,
        ix: 0,
        iy: 0,
    });
    // Two frames: the bus queues the frame interrupt at the first
    // 69888-T-state boundary; run_budget raises the CPU's line and
    // accepts it (EI's enable landed after the HALT).
    m.run_budget(2 * i8080_core::SP_FRAME_TSTATES);
    assert_eq!(
        m.cpu.pc(),
        0x8200,
        "IM 2 calls to the word stored at (I << 8) | 0xFF — the floating bus"
    );
}
