//! TEMPORARY debug: does mem[5C3B] bit 1 ever get set during boot?
use i8080_core::Bus;

#[test]
fn dump_screen() {
    let rom = include_bytes!("../../roms/48.rom");
    let mut m = i8080_cli::spectrum::SpectrumMachine::new(rom);
    for frame in 1..=85u64 {
        m.frame();
        if frame >= 70 {
            println!(
                "frame {frame}: mem[5c3b]={:02x} mem[5c3c]={:02x} ix={:04x} pc={:04x}",
                m.bus.read(0x5C3B),
                m.bus.read(0x5C3C),
                m.cpu.get_state().ix,
                m.cpu.pc()
            );
        }
    }
}
