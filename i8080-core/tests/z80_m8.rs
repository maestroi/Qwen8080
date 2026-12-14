//! M8 — ZEXDOC group replay: the twelve groups that failed end to end
//! before the M8 core fix (`./checks/z03.sh` stood at 55 of 67 OK then)
//! replayed case by case with ZEXDOC's own harness algorithm, against
//! the expected CRCs the reference recorded on real Z80 hardware.
//!
//! Ground truth: `.git/openloop-ref/zexdoc.z80` — the tstr vectors
//! (20 bytes: insn(4) memop(2) iy(2) ix(2) hl(2) de(2) bc(2) flags(1)
//! acc(1) sp(2)), the counter/shifter enumeration (scan position outer,
//! counter inner; counter = little-endian index over the compacted
//! incmask set bits — bit k of the counter flips the k-th set inc bit;
//! the shifter is a single bit walking 0..s-1, one position per counter
//! cycle; HALT cases are skipped without a CRC update), and the CRC
//! itself (initcrc FFFFFFFF, the standard reflected CRC-32 table
//! 0xEDB88320 stored big-endian as in crctab — entry 1 = 077h,007h,
//! 030h,096h — updcrc: idx = crc[3]^byte, new = [e0, e1^old0, e2^old1,
//! e3^old2], compared in memory order against the source's db lines).
//! The three harness-check groups (adc16, neg, daa) PASS on the core
//! today; reproducing their expected CRCs validates the enumeration
//! before the twelve failing groups are trusted.
//!
//! The machine state sits at ZEXDOC's own msbt address 0103h (org 100h
//! plus the 3-byte `jp start`); the real image's first bytes (C3 13 01
//! at 0100h, start's code at 0113h) are preset so instructions that
//! read past the state (cpi1/cpd1/rld/alu8x/ld8rrx with hl/ix/iy near
//! msbt) read what the reference run read. Flags enter via POP AF (F
//! at the low address, as test:'s `ld sp,msbt+2; pop ...; pop af`
//! pins) and the CRC's flags byte is the pushed F masked with the
//! group's mask, exactly as flgmsk does; the 16 CRC bytes are
//! memop(2, post-run), the twelve pushed bytes (iy..bc, F masked, A),
//! then sp(2) from spat.

use i8080_core::{Bus, Cpu, CpuKind};

const MSBT: u16 = 0x0103;

struct Ram(Vec<u8>);

impl Bus for Ram {
    fn read(&mut self, addr: u16) -> u8 {
        self.0[addr as usize]
    }
    fn write(&mut self, addr: u16, v: u8) {
        self.0[addr as usize] = v;
    }
}

/// The standard CRC-32 (reflected 0xEDB88320) table, big-endian bytes —
/// ZEXDOC's crctab (entry 1 = 077h,007h,030h,096h = 0x77073096).
fn table() -> Vec<[u8; 4]> {
    (0..256u32)
        .map(|i| {
            let mut c = i;
            for _ in 0..8 {
                c = if c & 1 != 0 {
                    (c >> 1) ^ 0xEDB8_8320
                } else {
                    c >> 1
                };
            }
            [(c >> 24) as u8, (c >> 16) as u8, (c >> 8) as u8, c as u8]
        })
        .collect()
}

/// updcrc: a = the next byte, crc = the running 4-byte big-endian value.
fn updcrc(crc: &mut [u8; 4], t: &[[u8; 4]], byte: u8) {
    let e = &t[(crc[3] ^ byte) as usize];
    *crc = [e[0], e[1] ^ crc[0], e[2] ^ crc[1], e[3] ^ crc[2]];
}

struct Group {
    name: &'static str,
    mask: u8,
    base: [u8; 20],
    inc: [u8; 20],
    scan: [u8; 20],
    expect: [u8; 4],
}

/// One tstr line's arguments in the state's byte order. The ten
/// arguments mirror tstr's own ten, so the allow is deliberate.
#[allow(clippy::too_many_arguments)]
const fn case(
    insn: &[u8],
    memop: u16,
    iy: u16,
    ix: u16,
    hl: u16,
    de: u16,
    bc: u16,
    flags: u8,
    acc: u8,
    sp: u16,
) -> [u8; 20] {
    let mut c = [0u8; 20];
    let mut i = 0;
    while i < insn.len() {
        c[i] = insn[i];
        i += 1;
    }
    c[4] = memop as u8;
    c[5] = (memop >> 8) as u8;
    c[6] = iy as u8;
    c[7] = (iy >> 8) as u8;
    c[8] = ix as u8;
    c[9] = (ix >> 8) as u8;
    c[10] = hl as u8;
    c[11] = (hl >> 8) as u8;
    c[12] = de as u8;
    c[13] = (de >> 8) as u8;
    c[14] = bc as u8;
    c[15] = (bc >> 8) as u8;
    c[16] = flags;
    c[17] = acc;
    c[18] = sp as u8;
    c[19] = (sp >> 8) as u8;
    c
}

/// The set-bit positions (byte index, bit) LSB-first across 20 bytes —
/// the compacted counter / shifter bit order.
fn bits(v: &[u8; 20]) -> Vec<(usize, u8)> {
    let mut out = Vec::new();
    for (b, &byte) in v.iter().enumerate() {
        for bit in 0..8 {
            if byte & (1 << bit) != 0 {
                out.push((b, bit));
            }
        }
    }
    out
}

/// One test case: preset the state + image bytes, run the instruction
/// like the reference's fall-through (instruction then the zero padding
/// = NOPs), then chain the 16 state bytes into the running crc — the
/// reference's crcval accumulates across every case and byte and is
/// compared against the expected db lines only at the group's end.
fn run_case(
    t: &[[u8; 4]],
    g: &Group,
    bus: &mut Ram,
    case: &[u8; 20],
    crc: &mut [u8; 4],
    dbg: bool,
) {
    for (a, v) in [
        (0x0100, 0xC3),
        (0x0101, 0x13),
        (0x0102, 0x01),
        (0x0113, 0x2A),
        (0x0114, 0x06),
        (0x0115, 0x00),
        (0x0116, 0xF9),
        (0x0117, 0x11),
        (0x0118, 0xDA),
        (0x0119, 0x1D),
        (0x011A, 0x0E),
        (0x011B, 0x09),
        (0x011C, 0xCD),
        (0x011D, 0xCE),
        (0x011E, 0x1D),
        (0x011F, 0x21),
    ] {
        bus.write(a, v);
    }
    for i in 0..16 {
        bus.write(MSBT + i as u16, case[4 + i]);
    }
    // Setup at 0x4000: load the registers, then F/A from the state's
    // flags/acc bytes via POP AF, then SP from the state's sp field.
    let mut prog = vec![0xDD, 0x21, case[8], case[9]]; // LD IX,ix
    prog.extend_from_slice(&[0xFD, 0x21, case[6], case[7]]); // LD IY,iy
    prog.extend_from_slice(&[0x21, case[10], case[11]]); // LD HL,hl
    prog.extend_from_slice(&[0x11, case[12], case[13]]); // LD DE,de
    prog.extend_from_slice(&[0x01, case[14], case[15]]); // LD BC,bc
    prog.extend_from_slice(&[0x31, 0x0F, 0x01, 0xF1]); // LD SP,010Fh; POP AF
    prog.extend_from_slice(&[0x31, case[18], case[19]]); // LD SP,sp
    prog.extend_from_slice(&[0xC3, 0x00, 0x80]); // JP 8000h
    for (i, &b) in prog.iter().enumerate() {
        bus.write(0x4000 + i as u16, b);
    }
    for (i, &b) in case.iter().take(4).enumerate() {
        bus.write(0x8000 + i as u16, b);
    }
    // Tail at 0x8004: save SP (the reference's spat), push the state
    // like the reference's test:, jump to the sentinel.
    let tail = [
        0xED, 0x73, 0x00, 0xE0, // LD (0E000h),SP
        0xF5, 0xC5, 0xD5, 0xE5, 0xDD, 0xE5, 0xFD, 0xE5, // PUSH AF BC DE HL IX IY
        0xC3, 0x00, 0x90, // JP 9000h
    ];
    for (i, &b) in tail.iter().enumerate() {
        bus.write(0x8004 + i as u16, b);
    }
    let mut cpu = Cpu::with_kind(CpuKind::Z80);
    cpu.set_pc(0x4000);
    for _ in 0..64 {
        if cpu.pc() == 0x9000 {
            break;
        }
        cpu.step(bus);
    }
    assert_eq!(
        cpu.pc(),
        0x9000,
        "{}: the case never reached the tail",
        g.name
    );
    let sp = u16::from(bus.read(0xE000)) | (u16::from(bus.read(0xE001)) << 8);
    if dbg {
        let mut dump = Vec::new();
        for i in 0..2 {
            dump.push(bus.read(MSBT + i as u16));
        }
        for i in 0..12 {
            let mut b = bus.read(sp.wrapping_sub(12).wrapping_add(i as u16));
            if i == 10 {
                b &= g.mask;
            }
            dump.push(b);
        }
        for i in 0..2 {
            dump.push((sp >> (8 * i)) as u8);
        }
        eprintln!("{}: case {:02x?} bytes {:02x?}", g.name, &case[0..4], dump);
    }
    // memop(2) as the reference copies it after the run, then the twelve
    // pushed bytes (iy..bc, F masked, A), then sp(2) — chained into crc.
    for i in 0..2 {
        updcrc(crc, t, bus.read(MSBT + i as u16));
    }
    for i in 0..12 {
        let mut b = bus.read(sp.wrapping_sub(12).wrapping_add(i as u16));
        if i == 10 {
            b &= g.mask;
        }
        updcrc(crc, t, b);
    }
    for i in 0..2 {
        updcrc(crc, t, (sp >> (8 * i)) as u8);
    }
}

fn assert_group(g: &Group) {
    let dbg = std::env::var("M8_DBG").is_ok();
    let t = table();
    let mut bus = Ram(vec![0; 65_536]);
    let inc = bits(&g.inc);
    let scan = bits(&g.scan);
    // The shifter's stop bit sits one position past the last scan bit:
    // after position ds-1's cycle the shift returns Z (the AND check
    // precedes the rotate), so position ds runs a full counter cycle
    // too — with no scan bit ds to flip, inc-only mangling. Empty
    // scanmask: the first shift ANDs immediately -> NZ, one position.
    let positions = scan.len() + 1;
    let n = 1u32 << inc.len();
    let mut crc = [0xFFu8; 4];
    let mut ran = 0u64;
    // The first case is the raw base copied by stt (no counter/shifter
    // mangling); every later case is rebuilt by tlp3/setup with the
    // current scanner state — so the s=0 block runs c=1..n-1 and the
    // raw base stands in for c=0.
    let is_halt = |case: &[u8; 20]| case[0] == 0x76 || (case[0] & 0xDF == 0xDD && case[1] == 0x76);
    if !is_halt(&g.base) {
        run_case(&t, g, &mut bus, &g.base, &mut crc, dbg);
        ran += 1;
    }
    for s in 0..positions {
        let c0 = if s == 0 { 1 } else { 0 };
        for c in c0..n {
            let mut case = g.base;
            for (i, &(b, bit)) in inc.iter().enumerate() {
                if (c >> i) & 1 != 0 {
                    case[b] ^= 1 << bit;
                }
            }
            for (j, &(b, bit)) in scan.iter().enumerate() {
                if j == s {
                    case[b] ^= 1 << bit;
                }
            }
            // The reference skips HALT without a CRC update.
            if is_halt(&case) {
                continue;
            }
            run_case(&t, g, &mut bus, &case, &mut crc, dbg);
            ran += 1;
        }
    }
    assert_eq!(crc, g.expect, "{}: {} cases, final crc", g.name, ran);
}

// ---- harness-check groups: these PASS on the core today ----

const ADC16: Group = Group {
    name: "adc16",
    mask: 0xC7,
    base: case(
        &[0xED, 0x42],
        0x832C,
        0x4F88,
        0xF22B,
        0xB339,
        0x7E1F,
        0x1563,
        0xD3,
        0x89,
        0x465E,
    ),
    inc: case(&[0x00, 0x38], 0, 0, 0, 0xF821, 0, 0, 0, 0, 0),
    scan: case(&[], 0, 0, 0, 0xFFFF, 0xFFFF, 0xFFFF, 0xD7, 0, 0xFFFF),
    expect: [0xF8, 0xB4, 0xEA, 0xA9],
};

const NEG: Group = Group {
    name: "neg",
    mask: 0xD7,
    base: case(
        &[0xED, 0x44],
        0x38A2,
        0x5F6B,
        0xD934,
        0x57E4,
        0xD2D6,
        0x4642,
        0x43,
        0x5A,
        0x09CC,
    ),
    inc: case(&[], 0, 0, 0, 0, 0, 0, 0xD7, 0xFF, 0),
    scan: case(&[], 0, 0, 0, 0, 0, 0, 0, 0, 0),
    expect: [0x6A, 0x3C, 0x3B, 0xBD],
};

const DAA: Group = Group {
    name: "daa",
    mask: 0xD7,
    base: case(
        &[0x27],
        0x2141,
        0x09FA,
        0x1D60,
        0xA559,
        0x8D5B,
        0x9079,
        0x04,
        0x8E,
        0x299D,
    ),
    inc: case(&[0x18], 0, 0, 0, 0, 0, 0, 0xD7, 0xFF, 0),
    scan: case(&[], 0, 0, 0, 0, 0, 0, 0, 0, 0),
    expect: [0x9B, 0x4B, 0xA6, 0x75],
};

// ---- the twelve failing groups ----

const ADD16: Group = Group {
    name: "add hl",
    mask: 0xC7,
    base: case(
        &[0x09],
        0xC4A5,
        0xC4C7,
        0xD226,
        0xA050,
        0x58EA,
        0x8566,
        0xC6,
        0xDE,
        0x9BC9,
    ),
    inc: case(&[0x30], 0, 0, 0, 0xF821, 0, 0, 0, 0, 0),
    scan: case(&[], 0, 0, 0, 0xFFFF, 0xFFFF, 0xFFFF, 0xD7, 0, 0xFFFF),
    expect: [0x89, 0xFD, 0xB6, 0x35],
};

const ADD16X: Group = Group {
    name: "add ix",
    mask: 0xC7,
    base: case(
        &[0xDD, 0x09],
        0xDDAC,
        0xC294,
        0x635B,
        0x33D3,
        0x6A76,
        0xFA20,
        0x94,
        0x68,
        0x36F5,
    ),
    inc: case(&[0x00, 0x30], 0, 0, 0xF821, 0, 0, 0, 0, 0, 0),
    scan: case(&[], 0, 0, 0xFFFF, 0, 0xFFFF, 0xFFFF, 0xD7, 0, 0xFFFF),
    expect: [0xC1, 0x33, 0x79, 0x0B],
};

const ADD16Y: Group = Group {
    name: "add iy",
    mask: 0xC7,
    base: case(
        &[0xFD, 0x09],
        0xC7C2,
        0xF407,
        0x51C1,
        0x3E96,
        0x0BF4,
        0x510F,
        0x92,
        0x1E,
        0x71EA,
    ),
    inc: case(&[0x00, 0x30], 0, 0xF821, 0, 0, 0, 0, 0, 0, 0),
    scan: case(&[], 0, 0xFFFF, 0, 0, 0xFFFF, 0xFFFF, 0xD7, 0, 0xFFFF),
    expect: [0xE8, 0x81, 0x7B, 0x9E],
};

const ALU8I: Group = Group {
    name: "aluop a,nn",
    mask: 0xD7,
    base: case(
        &[0xC6],
        0x9140,
        0x7E3C,
        0x7A67,
        0xDF6D,
        0x5B61,
        0x0B29,
        0x10,
        0x66,
        0x85B2,
    ),
    inc: case(&[0x38], 0, 0, 0, 0, 0, 0, 0, 0xFF, 0),
    scan: case(&[0x00, 0xFF], 0, 0, 0, 0, 0, 0, 0xD7, 0, 0),
    expect: [0x48, 0x79, 0x93, 0x60],
};

const ALU8R: Group = Group {
    name: "aluop a,<b..a>",
    mask: 0xD7,
    base: case(
        &[0x80],
        0xC53E,
        0x573A,
        0x4C4D,
        MSBT,
        0xE309,
        0xA666,
        0xD0,
        0x3B,
        0xADBB,
    ),
    inc: case(&[0x3F], 0, 0, 0, 0, 0, 0, 0, 0xFF, 0),
    scan: case(&[], 0x00FF, 0, 0, 0, 0xFFFF, 0xFFFF, 0xD7, 0, 0),
    expect: [0xFE, 0x43, 0xB0, 0x16],
};

const ALU8RX: Group = Group {
    name: "aluop a,<ixh,ixl,iyh,iyl>",
    mask: 0xD7,
    base: case(
        &[0xDD, 0x84],
        0xD6F7,
        0xC76E,
        0xACCF,
        0x2847,
        0x22DD,
        0xC035,
        0xC5,
        0x38,
        0x234B,
    ),
    inc: case(&[0x20, 0x39], 0, 0, 0, 0, 0, 0, 0, 0xFF, 0),
    scan: case(&[], 0x00FF, 0, 0, 0, 0xFFFF, 0xFFFF, 0xD7, 0, 0),
    expect: [0xA4, 0x02, 0x6D, 0x5A],
};

const ALU8X: Group = Group {
    name: "aluop a,(<ix,iy>+1)",
    mask: 0xD7,
    base: case(
        &[0xDD, 0x86, 0x01],
        0x90B7,
        MSBT - 1,
        MSBT - 1,
        0x32FD,
        0x406E,
        0xC1DC,
        0x45,
        0x6E,
        0xE5FA,
    ),
    inc: case(&[0x20, 0x38], 0, 1, 1, 0, 0, 0, 0, 0xFF, 0),
    scan: case(&[], 0x00FF, 0, 0, 0, 0, 0, 0xD7, 0, 0),
    expect: [0xE8, 0x49, 0x67, 0x6E],
};

const CPD1: Group = Group {
    name: "cpd<r>",
    mask: 0xD7,
    base: case(
        &[0xED, 0xA9],
        0xC7B6,
        0x72B4,
        0x18F6,
        MSBT + 17,
        0x8DBD,
        1,
        0xC0,
        0x30,
        0x94A3,
    ),
    // The listing's tstr says bc=010h here, but the fixture ROM's
    // compiled incmask is 0ah (fixtures/ZEXDOC.COM, 64 bytes before the
    // expected crc); only the fixture's vector reproduces the reference
    // crc a87e6cfa (the listing's does not, under any DE/flag semantics).
    inc: case(&[0x00, 0x10], 0, 0, 0, 0, 0, 0x0A, 0, 0xFF, 0),
    scan: case(&[], 0, 0, 0, 0, 0, 0, 0xD7, 0, 0),
    expect: [0xA8, 0x7E, 0x6C, 0xFA],
};

const CPI1: Group = Group {
    name: "cpi<r>",
    mask: 0xD7,
    base: case(
        &[0xED, 0xA1],
        0x4D48,
        0xAF4A,
        0x906B,
        MSBT,
        0x4E71,
        1,
        0x93,
        0x6A,
        0x907C,
    ),
    // As cpd1: the fixture's incmask (0ah) reproduces the reference crc
    // 06deb356; the listing's 010h does not.
    inc: case(&[0x00, 0x10], 0, 0, 0, 0, 0, 0x0A, 0, 0xFF, 0),
    scan: case(&[], 0, 0, 0, 0, 0, 0, 0xD7, 0, 0),
    expect: [0x06, 0xDE, 0xB3, 0x56],
};

const LD8IXY: Group = Group {
    name: "ld <ixh,ixl,iyh,iyl>,nn",
    mask: 0xD7,
    base: case(
        &[0xDD, 0x26],
        0x3C53,
        0x4640,
        0xE179,
        0x7711,
        0xC107,
        0x1AFA,
        0x81,
        0xAD,
        0x5D9B,
    ),
    inc: case(&[0x20, 0x08], 0, 0, 0, 0, 0, 0, 0, 0, 0),
    scan: case(&[], 0, 0, 0, 0, 0, 0, 0, 0xFF, 0),
    expect: [0x24, 0xE8, 0x82, 0x8B],
};

const LD8RRX: Group = Group {
    name: "ld <bcdexya>,<bcdexya>",
    mask: 0xD7,
    base: case(
        &[0xDD, 0x40],
        0xBCC5,
        MSBT,
        MSBT,
        MSBT,
        0x2FC2,
        0x98C0,
        0x83,
        0x1F,
        0x3BCD,
    ),
    inc: case(&[0x20, 0x3F], 0, 0, 0, 0, 0, 0, 0, 0, 0),
    scan: case(&[], 0x00FF, 0, 0, 0, 0xFFFF, 0xFFFF, 0xD7, 0xFF, 0),
    expect: [0x47, 0x8B, 0xA3, 0x6B],
};

const RLD: Group = Group {
    name: "<rrd,rld>",
    mask: 0xD7,
    base: case(
        &[0xED, 0x67],
        0x91CB,
        0xC48B,
        0xFA62,
        MSBT,
        0xE720,
        0xB479,
        0x40,
        0x06,
        0x8AE2,
    ),
    inc: case(&[0x00, 0x08], 0xFF, 0, 0, 0, 0, 0, 0, 0, 0),
    scan: case(&[], 0, 0, 0, 0, 0, 0, 0xD7, 0xFF, 0),
    expect: [0x95, 0x5B, 0xA3, 0x26],
};

#[test]
fn harness_check_adc16() {
    assert_group(&ADC16);
}

#[test]
fn harness_check_neg() {
    assert_group(&NEG);
}

#[test]
fn harness_check_daa() {
    assert_group(&DAA);
}

#[test]
fn m8_add16() {
    assert_group(&ADD16);
}

#[test]
fn m8_add16x() {
    assert_group(&ADD16X);
}

#[test]
fn m8_add16y() {
    assert_group(&ADD16Y);
}

#[test]
fn m8_alu8i() {
    assert_group(&ALU8I);
}

#[test]
fn m8_alu8r() {
    assert_group(&ALU8R);
}

#[test]
fn m8_alu8rx() {
    assert_group(&ALU8RX);
}

#[test]
fn m8_alu8x() {
    assert_group(&ALU8X);
}

#[test]
fn m8_cpd1() {
    assert_group(&CPD1);
}

#[test]
fn m8_cpi1() {
    assert_group(&CPI1);
}

#[test]
fn m8_ld8ixy() {
    assert_group(&LD8IXY);
}

#[test]
fn m8_ld8rrx() {
    assert_group(&LD8RRX);
}

#[test]
fn m8_rld() {
    assert_group(&RLD);
}
