//! M5b — F2 saves the running machine: the keys file's `F2` is a host key
//! (not a matrix key), and the save is a .z80 version 1 snapshot per
//! z80format.htm (fetched this increment; the same table
//! wiki/M5a Snapshot Loader records): the 30-byte header — A, F, BC, HL, PC
//! at 6-7, SP, I, R (bit 7 in the flags' bit 0), flags (bits 1-3 border,
//! bit 5 compressed), DE, BC', DE', HL', A', F', IY, IX, IFF1, IFF2, IM —
//! then the 48K compressed with `ED ED xx yy` and ended `00 ED ED 00`. The
//! expected header bytes below come from that table and the machine state
//! set through the public core surface, never from this program's output;
//! the RAM is read back through a decompressor written here from the spec.
use i8080_cli::spectrum::{self, HostKey};
use i8080_core::Bus;
use std::path::{Path, PathBuf};

fn dir() -> PathBuf {
    let d = std::env::temp_dir().join(format!("i8080-sp-f2-save-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A machine with a known, fully distinct state: every register byte, the
/// shadow set, I, R (with bit 7 set, so the flags bit 0 route is pinned),
/// IM, IFF1/IFF2, the border, and a RAM image with a long zero run, an
/// ED run and a mixed region.
fn machine_with_state() -> spectrum::SpectrumMachine {
    let mut m = spectrum::SpectrumMachine::new(spectrum::SP48_ROM);
    m.cpu.set_state(&i8080_core::RegState {
        pc: 0x8000,
        sp: 0xc000,
        a: 0x11,
        f: 0x02,
        b: 0x22,
        c: 0x33,
        d: 0x44,
        e: 0x55,
        h: 0x66,
        l: 0x77,
        ix: 0x9988,
        iy: 0xaabb,
    });
    m.cpu.set_shadow(0x1122, 0x3344, 0x5566, 0x7788);
    m.cpu.set_i(0xab);
    m.cpu.set_r_reg(0xcd); // bit 7 set: R's high bit rides flags bit 0
    m.cpu.set_im(1);
    m.cpu.set_iff2(true);
    m.cpu.set_int_on(true);
    m.bus.set_border(3);
    for i in 0..49152usize {
        let v = match i {
            0..=255 => 0x00,      // a zero run (codes as ED ED xx yy)
            256..=300 => 0xED,    // an ED run (codes as ED ED nn ED)
            _ => (i % 251) as u8, // mixed
        };
        m.bus.write(0x4000 + i as u16, v);
    }
    m
}

/// The spec's decompressor (z80format.htm): a byte that is not 0xED is a
/// literal; 0xED 0xED xx yy repeats yy xx times; 0xED + non-ED emits both
/// literals. Stops at the 4-byte end marker.
fn z80_decompress_spec(src: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut off = 0;
    while off < src.len() {
        if src.len() - off >= 4 && src[off..off + 4] == [0x00, 0xED, 0xED, 0x00] {
            break;
        }
        let b = src[off];
        off += 1;
        if b == 0xED {
            if off >= src.len() {
                panic!("truncated");
            }
            let c = src[off];
            off += 1;
            if c == 0xED {
                let n = src[off] as usize;
                let v = src[off + 1];
                off += 2;
                for _ in 0..n {
                    out.push(v);
                }
            } else {
                out.push(b);
                out.push(c);
            }
        } else {
            out.push(b);
        }
    }
    out
}

/// The F2 host key: `F2` in the keys file is not a matrix key — it parses to
/// one event carrying the save host key.
#[test]
fn f2_parses_as_the_save_host_key() {
    let p = dir().join("f2-keys.txt");
    std::fs::write(&p, "500 F2 press\n").unwrap();
    let events = spectrum::parse_keys(&p).unwrap();
    assert_eq!(events.len(), 1, "F2 is one event, not a chord");
    let ev = &events[0];
    assert_eq!(ev.frame, 500);
    assert!(ev.pressed);
    assert_eq!(ev.host, Some(HostKey::Save));
}

/// The saved file is the documented v1 layout: the 30-byte header carries
/// every register at its table offset (PC at 6-7, R's bit 7 in the flags'
/// bit 0, the border in flags bits 1-3, the compressed bit 5), the data
/// decompresses (spec decompressor) to exactly the machine's 48K, and the
/// stream ends `00 ED ED 00`.
#[test]
fn save_z80_v1_writes_the_documented_layout() {
    let m = machine_with_state();
    let want_ram: Vec<u8> = (0..49152u16)
        .map(|i| match i {
            0..=255 => 0x00,
            256..=300 => 0xED,
            _ => (i % 251) as u8,
        })
        .collect();
    let path = dir().join("saved.z80");
    spectrum::save_z80_v1(&m, &path).expect("save");
    let d = std::fs::read(&path).unwrap();
    assert!(d.len() > 30);
    let h = &d[..30];
    assert_eq!(h[0], 0x11, "A");
    assert_eq!(h[1], 0x02, "F");
    assert_eq!((h[2], h[3]), (0x33, 0x22), "BC, C first");
    assert_eq!((h[4], h[5]), (0x66, 0x77), "HL");
    assert_eq!((h[6], h[7]), (0x00, 0x80), "PC at bytes 6-7");
    assert_eq!((h[8], h[9]), (0x00, 0xC0), "SP");
    assert_eq!(h[10], 0xAB, "I");
    assert_eq!(h[11], 0x4D, "R, bit 7 not significant");
    assert_eq!(h[12] & 0x20, 0x20, "flags bit 5: compressed");
    assert_eq!((h[12] >> 1) & 7, 3, "flags bits 1-3: border");
    assert_eq!(h[12] & 1, 1, "flags bit 0: R's bit 7");
    assert_eq!((h[13], h[14]), (0x44, 0x55), "DE");
    assert_eq!((h[15], h[16]), (0x44, 0x33), "BC'");
    assert_eq!((h[17], h[18]), (0x66, 0x55), "DE'");
    assert_eq!((h[19], h[20]), (0x88, 0x77), "HL'");
    assert_eq!((h[21], h[22]), (0x11, 0x22), "A', F'");
    assert_eq!((h[23], h[24]), (0xBB, 0xAA), "IY");
    assert_eq!((h[25], h[26]), (0x88, 0x99), "IX");
    assert_eq!(h[27], 1, "IFF1 (0=DI, otherwise EI)");
    assert_eq!(h[28], 1, "IFF2");
    assert_eq!(h[29], 1, "IM");
    assert_eq!(&d[d.len() - 4..], &[0x00, 0xED, 0xED, 0x00], "end marker");
    let ram = z80_decompress_spec(&d[30..d.len() - 4]);
    assert_eq!(ram, want_ram, "the 48K round-trips through the compression");
}

/// The round trip through the product's own loader: what F2 saved loads back
/// to the same machine (the moment the save froze).
#[test]
fn saved_z80_loads_back_to_the_same_machine() {
    let m = machine_with_state();
    let path = dir().join("round.z80");
    spectrum::save_z80_v1(&m, &path).expect("save");
    let m2 = spectrum::load_snapshot(spectrum::SP48_ROM, &path).unwrap();
    let (s1, s2) = (m.cpu.get_state(), m2.cpu.get_state());
    for (name, x, y) in [
        ("pc", s1.pc, s2.pc),
        ("sp", s1.sp, s2.sp),
        ("ix", s1.ix, s2.ix),
        ("iy", s1.iy, s2.iy),
    ] {
        assert_eq!(x, y, "{name} survived the round trip");
    }
    for (name, x, y) in [
        ("a", s1.a, s2.a),
        ("f", s1.f, s2.f),
        ("b", s1.b, s2.b),
        ("c", s1.c, s2.c),
        ("d", s1.d, s2.d),
        ("e", s1.e, s2.e),
        ("h", s1.h, s2.h),
        ("l", s1.l, s2.l),
    ] {
        assert_eq!(x, y, "{name} survived the round trip");
    }
    assert_eq!(m.cpu.shadow_regs(), m2.cpu.shadow_regs());
    assert_eq!(m.cpu.i(), m2.cpu.i());
    assert_eq!(m.cpu.r(), m2.cpu.r());
    assert_eq!(m.cpu.im(), m2.cpu.im());
    assert_eq!(m.cpu.iff2(), m2.cpu.iff2());
    assert_eq!(m.cpu.int_enabled(), m2.cpu.int_enabled());
    assert_eq!(m.bus.border(), m2.bus.border());
    for i in 0..49152u16 {
        assert_eq!(
            m.bus.peek(0x4000 + i),
            m2.bus.peek(0x4000 + i),
            "RAM byte {i:#06x}"
        );
    }
}

/// F2 mid-run through the public headless runner: the snapshot lands next to
/// the loaded file (its `.z80` name) and holds the machine's own state.
#[test]
fn f2_mid_run_saves_next_to_the_loaded_file() {
    // A crafted plain v1: the program `ld a,4; out (0xFE),a; jp self` at
    // 0xC000 (the mksnap fixture program), border black at load.
    let prog: &[u8] = &[0x3E, 0x04, 0xD3, 0xFE, 0xC3, 0x00, 0xC0];
    let mut h = vec![0u8; 30];
    h[6] = 0x00;
    h[7] = 0xC0; // PC 0xC000
    h[8] = 0x00;
    h[9] = 0xFF; // SP 0xFF00
    h[27] = 0; // DI — the frame IRQ would leave the PC inside the ROM handler
    h[28] = 1;
    h[29] = 1;
    let mut ram = vec![0u8; 49152];
    ram[0x8000..0x8000 + prog.len()].copy_from_slice(prog);
    let mut f = h;
    f.extend_from_slice(&ram);
    let snap = dir().join("game.z80");
    std::fs::write(&snap, &f).unwrap();
    let keys = dir().join("f2-run-keys.txt");
    std::fs::write(&keys, "10 F2 press\n").unwrap();
    let png = dir().join("f2-run.png");
    spectrum::run_headless_snapshot(spectrum::SP48_ROM, 20, &png, Some(&keys), &snap)
        .expect("headless run with F2");
    let out = dir().join("game.z80"); // next to the loaded file: same stem
    assert!(out.is_file(), "the snapshot was written");
    let d = std::fs::read(&out).unwrap();
    assert!(d.len() > 34, "header plus data");
    assert_eq!(
        (d[6], d[7]),
        (0x00, 0xC0),
        "the saved PC is the running program's"
    );
    assert_eq!(&d[d.len() - 4..], &[0x00, 0xED, 0xED, 0x00], "v1 end");
    let ram2 = z80_decompress_spec(&d[30..d.len() - 4]);
    assert_eq!(
        &ram2[0x8000..0x8000 + prog.len()],
        prog,
        "the program survived the save"
    );
    assert_eq!(
        (d[12] >> 1) & 7,
        4,
        "the border the program set is in the snapshot"
    );
}

/// The save path rule (GOAL: next to the loaded file, or in the current
/// directory): exercised through the runner above; here the headless no-file
/// form's target name is pinned so the cwd rule cannot drift.
#[test]
fn snapshot_save_path_rule() {
    let p: &Path = Path::new("fixtures/castaway/castawy.tap");
    assert_eq!(
        spectrum::snapshot_save_path(Some(p)),
        PathBuf::from("fixtures/castaway/castawy.z80")
    );
    assert_eq!(
        spectrum::snapshot_save_path(None),
        PathBuf::from("snapshot.z80")
    );
}
