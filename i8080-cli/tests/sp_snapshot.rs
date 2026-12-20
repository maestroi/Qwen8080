//! M5a — snapshots start where they were saved: the `.sna`/`.z80` boot
//! loaders. Fixtures are built here byte-by-byte from the documented
//! layouts (World of Spectrum FAQ formats.htm SNA table; z80format.htm v1/2/3
//! and the `ED ED xx yy` compression), never read back from this program's
//! own output. The green-border verdict (colour 4, GOAL's colour list) comes
//! from the crafted program `ld a,4; out (0xFE),a; jp self` at the saved PC.
use i8080_cli::spectrum;
use i8080_core::Bus;

/// The test program: border green, then spin (no HALT, so no interrupt
/// dependence).
const PROG: &[u8] = &[0x3E, 0x04, 0xD3, 0xFE, 0xC3, 0x00, 0xC0];

fn write_tmp(name: &str, data: &[u8]) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("i8080-sp-snapshot-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join(name);
    std::fs::write(&p, data).unwrap();
    p
}

/// RAM image (49152 bytes, 0x4000-0xFFFF) with PROG at `prog_addr`.
fn ram_with(prog_addr: u16) -> Vec<u8> {
    let mut ram = vec![0u8; 49152];
    let off = (prog_addr - 0x4000) as usize;
    ram[off..off + PROG.len()].copy_from_slice(PROG);
    ram
}

/// The `ED ED xx yy` compression (z80format.htm): runs of at least five equal
/// bytes coded as `ED ED xx yy`; runs of ED's of two or more coded as
/// `ED ED 02 ED`; a literal ED followed by a coded run keeps one byte of the
/// run literal (the spec's `ED 6*00` -> `ED 00 ED ED 05 00`).
fn z80_compress(data: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut i = 0;
    let mut prev_ed = false;
    while i < data.len() {
        let mut n = 1;
        while i + n < data.len() && data[i + n] == data[i] {
            n += 1;
        }
        let v = data[i];
        if v == 0xED && n >= 2 {
            let mut left = n;
            while left > 0 {
                let c = left.min(255) as u8;
                out.extend_from_slice(&[0xED, 0xED, c, 0xED]);
                left -= c as usize;
            }
            i += n;
            prev_ed = true;
            continue;
        }
        if n >= 5 && !(prev_ed && n < 6) {
            let mut left = if prev_ed { n - 1 } else { n };
            if prev_ed {
                out.push(v); // break the ED-ED adjacency
            }
            while left >= 5 {
                let c = left.min(255) as u8;
                out.extend_from_slice(&[0xED, 0xED, c, v]);
                left -= c as usize;
            }
            for _ in 0..left {
                out.push(v);
            }
            i += n;
            prev_ed = false;
            continue;
        }
        out.push(v);
        prev_ed = v == 0xED;
        i += 1;
    }
    out
}

/// 30-byte .z80 header (z80format.htm v1): A, F, BC, HL, PC, SP, I, R,
/// flags, DE, BC', DE', HL', A', F', IY, IX, IFF1, IFF2, IM.
fn z80_header(pc: u16, sp: u16, flags: u8) -> Vec<u8> {
    let mut h = vec![0u8; 30];
    h[6] = (pc & 0xFF) as u8;
    h[7] = (pc >> 8) as u8;
    h[8] = (sp & 0xFF) as u8;
    h[9] = (sp >> 8) as u8;
    h[12] = flags;
    h[27] = 1; // IFF1: 0=DI, otherwise EI
    h[28] = 1; // IFF2
    h[29] = 1; // IM 1
    h
}

#[test]
fn sna_starts_at_the_saved_pc_and_runs() {
    // 27-byte header (formats.htm SNA table): I; HL',DE',BC',AF'; HL,DE,BC,
    // IY,IX; interrupt byte (bit 2 = IFF2, bit 0 = EI/DI); R; AF,SP;
    // IntMode; BorderColor; then 49152 RAM bytes. PC is on the stack at SP.
    let mut ram = ram_with(0xC000);
    let sp = 0xFF00u16;
    let soff = (sp - 0x4000) as usize;
    ram[soff] = 0x00; // PC 0xC000 little-endian at [SP]
    ram[soff + 1] = 0xC0;
    let mut h = vec![0u8; 27];
    h[19] = 0x05; // IFF1 (bit 0) + IFF2 (bit 2)
    h[23] = (sp & 0xFF) as u8;
    h[24] = (sp >> 8) as u8;
    h[25] = 1; // IM 1
    h[26] = 0; // border black — the program sets green
    let mut f = h;
    f.extend_from_slice(&ram);
    assert_eq!(f.len(), 49179);
    let p = write_tmp("hello-test.sna", &f);
    let mut m = spectrum::load_snapshot(spectrum::SP48_ROM, &p).unwrap();
    assert_eq!(m.cpu.pc(), 0xC000, "restarted at the saved PC");
    assert_eq!(m.cpu.sp(), sp + 2, "RETN popped the two bytes");
    for _ in 0..3 {
        m.frame();
    }
    assert_eq!(m.bus.border(), 4, "green border — the program ran");
}

#[test]
fn z80_v1_compressed_starts_at_the_saved_pc() {
    // v1: 30-byte header, PC at bytes 6-7; the 48K follows compressed
    // (flags bit 5) and ends with the 00 ED ED 00 marker.
    let h = z80_header(0xC000, 0xFF00, 0x20);
    let data = z80_compress(&ram_with(0xC000));
    let mut f = h;
    f.extend_from_slice(&data);
    f.extend_from_slice(&[0x00, 0xED, 0xED, 0x00]);
    let p = write_tmp("hello-v1-test.z80", &f);
    let mut m = spectrum::load_snapshot(spectrum::SP48_ROM, &p).unwrap();
    assert_eq!(m.cpu.pc(), 0xC000);
    assert_eq!(m.cpu.sp(), 0xFF00);
    for _ in 0..3 {
        m.frame();
    }
    assert_eq!(m.bus.border(), 4);
}

#[test]
fn z80_v2_blocks_and_pages_load() {
    // PC = 0 at bytes 6-7 means v2: the extra-header length (23) follows at
    // byte 30, the real PC at 32-33, then memory blocks — 2-byte length
    // (0xFFFF = 16384 uncompressed), page number, data. Page 8 = 0x4000.
    let mut h = z80_header(0, 0x0100, 0);
    // The extra header: its length (23) at 30-31, then 23 bytes — PC at
    // 32-33, hardware mode 0 (48K) at 34, the rest zero; blocks start at
    // 32 + 23 = 55 (z80format.htm's v2 field span).
    h.extend_from_slice(&[23, 0]);
    h.extend_from_slice(&[0x00, 0x40, 0]);
    h.extend_from_slice(&[0u8; 20]); // 32 + 23 = 55: blocks start there
    let mut page8 = vec![0u8; 16384]; // page 8 = 0x4000-0x7FFF, program at its base
                                      // Same program, spun back at 0x4000 (the shared PROG's jp target is
                                      // 0xC000 — empty here, and the NOP-walk would reach the ROM).
    page8[0..7].copy_from_slice(&[0x3E, 0x04, 0xD3, 0xFE, 0xC3, 0x00, 0x40]);
    let comp = z80_compress(&page8);
    let mut f = h;
    f.extend_from_slice(&(comp.len() as u16).to_le_bytes());
    f.push(8); // page number
    f.extend_from_slice(&comp);
    let p = write_tmp("hello-v2-test.z80", &f);
    let mut m = spectrum::load_snapshot(spectrum::SP48_ROM, &p).unwrap();
    assert_eq!(m.cpu.pc(), 0x4000);
    for _ in 0..3 {
        m.frame();
    }
    assert_eq!(m.bus.border(), 4);
}

#[test]
fn retn_pops_the_pc_and_copies_iff2_to_iff1() {
    // DIRECTION's M5a warning: the .sna restart rides on RETN — verify the
    // core's ED 4D against the documented effect (pop PC, IFF1 <- IFF2, no
    // flag effect).
    let mut m = spectrum::SpectrumMachine::new(spectrum::SP48_ROM);
    m.bus.write(0x4000, 0xED);
    m.bus.write(0x4001, 0x4D);
    m.bus.write(0xFF00, 0x34);
    m.bus.write(0xFF01, 0x12);
    m.cpu.set_state(&i8080_core::RegState {
        pc: 0x4000,
        sp: 0xFF00,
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
    m.cpu.set_iff2(true);
    m.cpu.set_int_on(false);
    m.cpu.step(&mut m.bus);
    assert_eq!(m.cpu.pc(), 0x1234);
    assert_eq!(m.cpu.sp(), 0xFF02);
    assert!(m.cpu.int_enabled(), "IFF1 <- IFF2");
}
