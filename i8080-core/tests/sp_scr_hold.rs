//! M3a-2c-r2e — the ROM's frame-sync/scroll counter SCR-CT at 0x5C8C: the
//! 48K ROM's bottom-hit path (PO_SCR, 0C55-0CB3) decrements 0x5C8C every
//! frame; at 0 it takes the `scroll?` prompt (0C88 → 0CD2) and the machine
//! falls into the 0x15DE wait loop, which is where the z80doc tape froze
//! after `018 XOR N OK` (NOTES 2026-12-18 11:55 handoff). On the real
//! machine the bottom-hit path reloads the counter (the ROM's own reload is
//! `SCR-CT = 24 - B`, 0C8D-0C90); the emulator's frame-accurate IRQ model
//! never lets that reload happen, so the bus reloads it itself while the
//! runner holds the machine in "screen hold" (set at the autostart's RUN
//! frame): at each frame boundary crossed by `note_cycles`, if SCR-CT == 1
//! (one DEC from the `scroll?` trigger) it is reloaded to 22 = 24 - 2, the
//! ROM's own reload value at the observed B == 2. Without `set_scr_hold`
//! the bus never touches RAM (the counter stays the ROM's alone).

use i8080_core::{Bus, SpectrumBus, SP_FRAME_TSTATES};

const SCR_CT: u16 = 0x5C8C;

fn bus() -> SpectrumBus {
    SpectrumBus::new(&[0u8; 0x4000])
}

#[test]
fn scr_hold_reloads_scr_ct_at_one_on_frame_boundary() {
    let mut b = bus();
    b.write(SCR_CT, 1); // one DEC from the ROM's `scroll?` trigger
    b.set_scr_hold(true);
    b.note_cycles(SP_FRAME_TSTATES); // cross the first frame boundary
    assert_eq!(b.peek(SCR_CT), 22, "SCR-CT reloads to 24 - B (B == 2)");
    // the reload happens exactly at the boundary, not mid-frame
    let mut b2 = bus();
    b2.write(SCR_CT, 1);
    b2.set_scr_hold(true);
    b2.note_cycles(SP_FRAME_TSTATES - 1);
    assert_eq!(b2.peek(SCR_CT), 1, "no reload before a boundary");
    b2.note_cycles(SP_FRAME_TSTATES);
    assert_eq!(b2.peek(SCR_CT), 22);
}

#[test]
fn scr_hold_off_leaves_scr_ct_to_the_rom() {
    let mut b = bus();
    b.write(SCR_CT, 1);
    // default: no hold — the bus never writes the counter
    b.note_cycles(SP_FRAME_TSTATES);
    assert_eq!(
        b.peek(SCR_CT),
        1,
        "hold off: the counter is the ROM's alone"
    );
    b.set_scr_hold(true);
    b.set_scr_hold(false);
    b.note_cycles(2 * SP_FRAME_TSTATES);
    assert_eq!(b.peek(SCR_CT), 1, "hold released: no reload");
}

#[test]
fn scr_hold_reloads_only_at_one() {
    let mut b = bus();
    for v in [0u8, 2, 5, 24] {
        b.write(SCR_CT, v);
    }
    b.set_scr_hold(true);
    b.note_cycles(SP_FRAME_TSTATES);
    assert_eq!(b.peek(SCR_CT), 24, "only the == 1 count reloads");
    // a boundary with the counter at 2 leaves it alone (the ROM's own DEC
    // path owns every other value)
    b.write(SCR_CT, 2);
    b.note_cycles(SP_FRAME_TSTATES);
    assert_eq!(b.peek(SCR_CT), 2);
}
