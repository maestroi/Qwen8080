//! M4c — the ULA's floating-bus IRQ vector is 0xFF, not 0x38 (ZEsarUX
//! ula.c:60: during INTA the ULA floats the data bus, so the CPU reads
//! 0xFF; the 21:06 handoff established it boot-safe — the game boots to
//! the title). The vector only rides IM 0/IM 2 (IM 1 always jumps to
//! 0038h), so the pulse is observed through IM 2: with I = 40h the
//! accepted interrupt must land at 40FFh — (I << 8) | 0xFF — not at
//! 4038h (the old `request_irq(0x38)` in `run_budget`).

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
    // Both candidate landings are self-jumps (JP nnnn), so the run
    // holds its landing address: the wrong vector (0x38 -> 4038h) parks
    // at 4038h, the floating-bus vector (0xFF -> 40FFh) at 40FFh.
    for a in [0x4038u16, 0x40FF] {
        m.bus.write(a, 0xC3);
        m.bus.write(a + 1, a as u8);
        m.bus.write(a + 2, (a >> 8) as u8);
    }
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
        0x40FF,
        "IM 2 accepts the ULA pulse at (I << 8) | 0xFF — the floating bus"
    );
}
