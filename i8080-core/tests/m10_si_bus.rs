//! M10 integration tests: the Space Invaders machine (SiBus) and the CPU
//! pieces it needs (DI/EI, interrupt acknowledgement).
//!
//! Ground truth, from the references — not from this emulator's output:
//! - GOAL.md "The machine (Space Invaders-compatible)": ROM 0000-1FFF, work
//!   RAM 2000-23FF mirrored from 4000, video RAM 2400-3FFF; port 1 bits
//!   (0 coin, 1 2P start, 2 1P start, 3 always 1, 4 fire, 5 left, 6 right),
//!   active high; the shift register (port 4 write shifts the 16-bit register
//!   right by 8 with the new byte in the high half, port 2 write sets the
//!   0-7 offset, port 3 read returns `(register >> (8 - offset)) & 0xFF`,
//!   "offset 0 gives the high byte, offset 7 gives 1 bit of the high byte and
//!   7 of the low byte"); CPU clock 1.9968 MHz, "about 33,000 cycles per
//!   frame"; two IRQs per frame: 0xCF (RST 1, to 0008h) at line 96 and 0xD7
//!   (RST 2, to 0010h) at the end of the picture (line 224).
//! - .git/openloop-ref/invaders-hardware.html: the same port/shift/IRQ
//!   description ("Writing to port 2 (bits 0,1,2) sets the offset", "Reading
//!   from port 3 returns said result", interrupts at lines 96 and 224).
//! - Intel 8080/8085 manual: DI disables interrupts immediately, EI enables
//!   them only after the next instruction has executed; an interrupt
//!   acknowledgement pushes the PC and jumps like a RST.

use i8080_core::{Bus, CpmBus, Cpu, SiBus, SI_FRAME_CYCLES};

/// 1.9968 MHz / 60 fps = 33,280 cycles per frame (GOAL.md: "about 33,000").
#[test]
fn frame_is_one_sixtieth_of_the_machine_clock() {
    assert_eq!(SI_FRAME_CYCLES, 33_280);
}

#[test]
fn memory_map_rom_ram_video_and_open_bus() {
    let rom: Vec<u8> = (0..0x2000u32).map(|i| (i % 251) as u8).collect();
    let mut bus = SiBus::new(&rom);
    // ROM 0000-1FFF: readable, writes ignored.
    assert_eq!(bus.read(0x0000), 0x00);
    assert_eq!(bus.read(0x1FFF), (0x1FFF % 251) as u8);
    bus.write(0x0000, 0xFF);
    assert_eq!(bus.read(0x0000), 0x00, "ROM writes must be ignored");
    // Work RAM 2000-23FF starts zeroed, reads/writes work.
    assert_eq!(bus.read(0x2000), 0x00);
    bus.write(0x2000, 0x42);
    assert_eq!(bus.read(0x2000), 0x42);
    bus.write(0x23FF, 0x99);
    assert_eq!(bus.read(0x23FF), 0x99);
    // Video RAM 2400-3FFF starts blank, reads/writes work.
    assert_eq!(bus.read(0x2400), 0x00);
    bus.write(0x2400, 0x5A);
    assert_eq!(bus.read(0x2400), 0x5A);
    bus.write(0x3FFF, 0xA5);
    assert_eq!(bus.read(0x3FFF), 0xA5);
    // Beyond the 4000 mirror: open bus (reads 0xFF, writes ignored).
    assert_eq!(bus.read(0x4400), 0xFF);
    bus.write(0x4400, 0x11);
    assert_eq!(bus.read(0x4400), 0xFF);
}

#[test]
fn work_ram_is_mirrored_from_4000() {
    let mut bus = SiBus::new(&[]);
    bus.write(0x2000, 0x77);
    assert_eq!(bus.read(0x4000), 0x77, "4000 must mirror 2000");
    bus.write(0x4000, 0x88);
    assert_eq!(bus.read(0x2000), 0x88, "a mirror write lands in 2000");
    bus.write(0x2100, 0x33);
    assert_eq!(bus.read(0x4100), 0x33, "the mirror covers the whole 1K");
}

#[test]
fn port1_inputs_active_high_with_always_one_bit3() {
    let mut bus = SiBus::new(&[]);
    // GOAL.md port 1: bit0 coin, bit1 2P start, bit2 1P start, bit3 always 1,
    // bit4 fire, bit5 left, bit6 right — active high.
    assert_eq!(bus.in_port(1), 0x08, "idle: only the always-1 bit reads");
    bus.set_inputs(0x01); // coin
    assert_eq!(bus.in_port(1), 0x09);
    assert_eq!(bus.in_port(1), 0x08, "a key pulse is consumed by the read");
    bus.set_inputs(0x50); // fire | right
    assert_eq!(bus.in_port(1), 0x58);
    bus.set_inputs(0x20); // left
    assert_eq!(bus.in_port(1), 0x28);
}

#[test]
fn shift_register_follows_the_goal_formula() {
    let mut bus = SiBus::new(&[]);
    // GOAL.md: writing port 4 shifts the 16-bit register right by 8 and puts
    // the new byte in the high half; writing port 2 sets an offset 0-7;
    // reading port 3 returns (register >> (8 - offset)) & 0xFF.
    bus.out_port(4, 0x3C); // first write ends in the low half
    bus.out_port(4, 0xA5); // second write ends in the high half -> 0xA53C
    bus.out_port(2, 0); // offset 0: "the high byte"
    assert_eq!(bus.in_port(3), 0xA5);
    bus.out_port(2, 7); // offset 7: "1 bit of the high byte and 7 of the low byte"
                        // (0xA53C >> 1) & 0xFF = 0x9E = 1 high bit (0xA5's lsb) + 0x3C's top 7.
    assert_eq!(bus.in_port(3), 0x9E);
    bus.out_port(2, 1); // (0xA53C >> 7) & 0xFF
    assert_eq!(bus.in_port(3), 0x4A);
    // Ports 3/5 writes are sounds, port 6 the watchdog: accepted, ignored.
    bus.out_port(3, 0xFF);
    bus.out_port(5, 0xFF);
    bus.out_port(6, 0xFF);
    bus.out_port(2, 0);
    assert_eq!(bus.in_port(3), 0xA5, "sound/watchdog writes change nothing");
}

#[test]
fn irqs_at_line_96_and_at_the_end_of_the_frame() {
    // 224 lines per frame; line 96 starts at 33,280 * 96 / 224 = 14,262.86
    // -> cycle 14,262 of the frame; line 224 is the frame end (cycle 33,280).
    let mut bus = SiBus::new(&[]);
    bus.note_cycles(14_261);
    assert_eq!(bus.take_irq(), None, "no IRQ before line 96");
    bus.note_cycles(14_262);
    assert_eq!(bus.take_irq(), Some(0xCF), "0xCF (RST 1) at line 96");
    assert_eq!(bus.take_irq(), None);
    bus.note_cycles(33_280);
    assert_eq!(bus.take_irq(), Some(0xD7), "0xD7 (RST 2) at line 224");
    // The next frame repeats: line 96 again 33,280 cycles later.
    bus.note_cycles(33_280 + 14_262);
    assert_eq!(bus.take_irq(), Some(0xCF));
    bus.note_cycles(33_280 + 33_280);
    assert_eq!(bus.take_irq(), Some(0xD7));
}

/// A tiny bus with a program at 0000h, so `step` can be driven instruction
/// by instruction (Cpu::new starts at pc 0000h).
struct ProgBus {
    mem: [u8; 0x100],
}

impl Bus for ProgBus {
    fn read(&mut self, addr: u16) -> u8 {
        self.mem[addr as usize]
    }
    fn write(&mut self, addr: u16, v: u8) {
        self.mem[addr as usize] = v;
    }
}

#[test]
fn di_disables_and_fb_enables_at_once() {
    // The sst `fb`/`dd fb`/`fd fb` goldens (1000 cases each, all ending
    // iff1 = iff2 = 1 whatever the initial flip-flops were — see
    // tests/sst_fb_ei.rs): FB sets IFF1 = IFF2 = 1 in its own instruction;
    // DI clears both at once. (The old deferred-enable model came from the
    // Intel manual's EI; the corpus overrides it for this core's FB.)
    let mut bus = ProgBus { mem: [0; 0x100] };
    bus.mem[0] = 0xFB; // EI
    bus.mem[1] = 0x00; // NOP
    bus.mem[2] = 0xF3; // DI
    let mut cpu = Cpu::new();
    assert!(!cpu.int_enabled(), "power-on: interrupts disabled");
    cpu.step(&mut bus); // EI
    assert!(cpu.int_enabled(), "EI: IFF1 = 1 at once");
    assert!(cpu.iff2(), "EI: IFF2 = 1 at once");
    cpu.step(&mut bus); // NOP
    assert!(cpu.int_enabled(), "NOP keeps them on");
    cpu.step(&mut bus); // DI
    assert!(!cpu.int_enabled(), "DI turns them off at once");
    assert!(!cpu.iff2(), "DI clears IFF2 at once");
}

#[test]
fn int_ack_pushes_the_pc_and_jumps_like_a_rst() {
    let mut bus = CpmBus::default();
    let mut cpu = Cpu::new(); // pc = 0000h, sp = 0000h
    cpu.int_ack(&mut bus, 0x0008); // the 0xCF vector: RST 1 -> 0008h
    assert_eq!(cpu.pc(), 0x0008);
    assert_eq!(cpu.sp(), 0xFFFE, "the PC pushed down two bytes (sp wraps)");
    assert_eq!(bus.read(0xFFFE), 0x00, "low byte of the old PC");
    assert_eq!(bus.read(0xFFFF), 0x00, "high byte of the old PC");
    assert_eq!(cpu.cycles(), 11, "an RST-sized interrupt service entry");
    assert_eq!(cpu.instructions(), 1);
}
