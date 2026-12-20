//! M5b — the .z80 v1 loader reads BC from bytes 2-3. z80format.htm's v1
//! header table (fetched this increment, quoted in wiki/M5a Snapshot Loader):
//! A(0), F(1), BC(2-3, LSB — C — first), HL(4-5), PC(6-7), SP(8-9), I(10),
//! R(11), flags(12), DE(13-14), BC'(15-16), DE'(17-18), HL'(19-20), A'(21),
//! F'(22), IY(23-24), IX(25-26), IFF1(27), IFF2(28), IM(29). The file below
//! is crafted byte-by-byte from that table — never from this program's
//! output — with BC distinct from DE' so the two slots cannot alias.
use i8080_cli::spectrum;
use std::path::PathBuf;

fn write_tmp(name: &str, data: &[u8]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("i8080-sp-z80-bc-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join(name);
    std::fs::write(&p, data).unwrap();
    p
}

#[test]
fn z80_v1_bc_lives_at_bytes_2_3_not_the_de_prime_slot() {
    // Plain v1 (flags 0): the 48K follows uncompressed. BC = 0x1234 (C = 0x34
    // at byte 2), DE' = 0x5678 (E' = 0x78 at byte 17). A loader that reads
    // BC from the DE' slot gets B = 0x78, C = 0x56.
    let mut h = vec![0u8; 30];
    h[2] = 0x34; // C
    h[3] = 0x12; // B
    h[6] = 0x00; // PC = 0xC000 (v1: non-zero)
    h[7] = 0xC0;
    h[8] = 0x00; // SP = 0xFF00
    h[9] = 0xFF;
    h[17] = 0x78; // E'
    h[18] = 0x56; // D'
    h[27] = 1; // IFF1
    h[28] = 1; // IFF2
    h[29] = 1; // IM 1
    let mut f = h;
    f.extend_from_slice(&vec![0u8; 49152]);
    let p = write_tmp("bc-test.z80", &f);
    let m = spectrum::load_snapshot(spectrum::SP48_ROM, &p).unwrap();
    let st = m.cpu.get_state();
    assert_eq!((st.b, st.c), (0x12, 0x34), "BC from bytes 2-3 (C first)");
    let (af2, bc2, de2, hl2) = m.cpu.shadow_regs();
    assert_eq!(de2, 0x5678, "DE' still from bytes 17-18");
    assert_eq!(bc2, 0, "BC' from bytes 15-16");
    assert_eq!((af2, hl2), (0, 0), "A'/HL' from their slots");
}
