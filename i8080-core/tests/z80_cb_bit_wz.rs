//! CB BIT b,(HL)'s X/Y flags come from the WZ high byte, and WZ
//! tracks the last memory read: after POP HL from 0x8800, WZ's high
//! byte is 0x88 even if HL is then pointed at 0x4400 (z80full tests
//! 071/072: the schedule pass's pops leave WZ in the 0x88xx data
//! area while HL = 0x880C — both 0x88 there; the distinguishing
//! case is a stale-WZ address whose high byte differs from H).
//!
//! Setup: stack at 0x8800 holds 0x34 0x12 (POP HL -> HL=0x1234,
//! WZ last read 0x8801); LXI H,0x4400 (no memory read, WZ stays
//! 0x8801); memory at 0x4400 = 0x00; CB 46 (BIT 0,(HL)) -> Z=1.
//! X/Y from WZ hi 0x88: bit3 = 1, bit5 = 0 (F bits 0x08 set,
//! 0x20 clear). From HL hi 0x44 it would be the reverse.

use i8080_core::{Bus, CpmBus, Cpu, CpuKind};

#[test]
fn cb_bit_hl_xy_follow_wz_set_by_pop() {
    let mut bus = CpmBus::default();
    bus.load(&[
        0x31, 0x00, 0x88, // LXI SP,0x8800
        0xE1, // POP HL
        0x21, 0x00, 0x44, // LXI H,0x4400
        0xCB, 0x46, // BIT 0,(HL)
    ]);
    bus.write(0x8800, 0x34);
    bus.write(0x8801, 0x12);
    bus.write(0x4400, 0x00);
    let mut cpu = Cpu::with_kind(CpuKind::Z80);
    cpu.set_pc(0x0100);
    cpu.step(&mut bus); // LXI SP
    cpu.step(&mut bus); // POP HL
    cpu.step(&mut bus); // LXI H
    cpu.step(&mut bus); // CB 46
    let f = cpu.get_state().f;
    assert_eq!(f & 0x40, 0x40, "Z set: bit 0 of (HL)=0x00 is clear");
    assert_eq!(f & 0x08, 0x08, "X = bit 3 of WZ high byte 0x88");
    assert_eq!(f & 0x20, 0, "Y = bit 5 of WZ high byte 0x88");
}
