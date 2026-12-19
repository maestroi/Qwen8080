//! TEMPORARY debug: single-step around the fill-loop exit.
use i8080_core::Bus;

#[test]
fn trace_boot() {
    let rom = include_bytes!("../../roms/48.rom");
    let mut m = i8080_cli::spectrum::SpectrumMachine::new(rom);
    for i in 0..197_200 {
        let pc = m.cpu.pc();
        let (a, h, l) = (m.cpu.a(), m.cpu.h(), m.cpu.l());
        m.cpu.step(&mut m.bus);
        if (196_600..=196_720).contains(&i) {
            let st = m.cpu.get_state();
            let hl = (u16::from(h) << 8) | u16::from(l);
            println!(
                "{i:6}: pc={pc:04x} a={a:02x} hl={hl:04x} mem[hl]={:02x} f={:02x} -> cycles={}",
                m.bus.read(hl),
                st.f,
                m.cpu.cycles()
            );
        }
    }
}
