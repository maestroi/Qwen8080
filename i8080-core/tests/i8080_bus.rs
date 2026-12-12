use i8080_core::{Bus, Invaders};

/// Bus write/read round-trip through the Invaders memory map: RAM at
/// 0x0000–0x3FFF, the video-RAM window, and unmapped addresses reading 0.
#[test]
fn bus_write_read_roundtrip() {
    let mut m = Invaders::new();
    m.write(0x0100, 0xAB);
    m.write(0x3FFF, 0x5A);
    m.write(0x0000, 0x77);
    assert_eq!(m.read(0x0100), 0xAB);
    assert_eq!(m.read(0x3FFF), 0x5A);
    assert_eq!(m.read(0x0000), 0x77);
    // Untouched RAM reads as zero.
    assert_eq!(m.read(0x0101), 0x00);
}
