//! Regression (suite): `fb`, `dd fb`, `fd fb` — the corpus goldens pin FB
//! (and its DD/FD-prefixed forms) as an ENABLE that sets IFF1 = IFF2 = 1
//! immediately: every case of the three files ends iff1 = iff2 = 1 whatever
//! the initial flip-flops were (fb.json: (1,1)x239, (1,0)x275, (0,0)x256,
//! (0,1)x230 — all -> (1,1)), every other register untouched, pc+1 (plain)
//! or pc+2 (prefixed), no memory writes. The core deferred the enable to
//! after the NEXT instruction (the `ei_pending` model), which only looked
//! green while the sst adapter left iff1/iff2 unreported; the ed-55 item
//! (66f0d78) made the adapter report them and the three files went red.
//! The suite is outside truth: FB sets both flip-flops at once.
//!
//! Cases are SingleStepTests verbatim (~/.cache/openloop/sst/z80/
//! {fb,dd fb,fd fb}.json): initial state, program bytes, expected finals.

use i8080_core::{Bus, Cpu, CpuKind, RegState};

/// A 64K RAM bus (no ports).
struct Ram(Vec<u8>);

impl Bus for Ram {
    fn read(&mut self, addr: u16) -> u8 {
        self.0[addr as usize]
    }
    fn write(&mut self, addr: u16, v: u8) {
        self.0[addr as usize] = v;
    }
}

/// sst case verbatim: golden's initial state + program bytes at the golden's
/// pc, one step, then the golden's expected finals (registers field by
/// field, plus the interrupt flip-flops).
fn check_case(name: &str, st: RegState, iff1: bool, iff2: bool, code: &[u8], want_pc: u16) {
    let mut ram = Ram(vec![0; 65536]);
    for (i, b) in code.iter().enumerate() {
        ram.0[(st.pc + i as u16) as usize] = *b;
    }
    let mut cpu = Cpu::with_kind(CpuKind::Z80);
    cpu.set_state(&st);
    cpu.set_int_on(iff1);
    cpu.set_iff2(iff2);
    cpu.step(&mut ram);
    let got = cpu.get_state();
    assert_eq!(got.pc, want_pc, "{name}: pc");
    for (field, g, w) in [
        ("sp", u32::from(got.sp), u32::from(st.sp)),
        ("a", u32::from(got.a), u32::from(st.a)),
        ("f", u32::from(got.f), u32::from(st.f)),
        ("b", u32::from(got.b), u32::from(st.b)),
        ("c", u32::from(got.c), u32::from(st.c)),
        ("d", u32::from(got.d), u32::from(st.d)),
        ("e", u32::from(got.e), u32::from(st.e)),
        ("h", u32::from(got.h), u32::from(st.h)),
        ("l", u32::from(got.l), u32::from(st.l)),
        ("ix", u32::from(got.ix), u32::from(st.ix)),
        ("iy", u32::from(got.iy), u32::from(st.iy)),
    ] {
        assert_eq!(g, w, "{name}: {field} untouched");
    }
    assert!(cpu.int_enabled(), "{name}: IFF1 = 1");
    assert!(cpu.iff2(), "{name}: IFF2 = 1");
    // The golden's ram holds only the program bytes and nothing is written:
    // the bytes at pc are still there (a write would have changed them).
    for (i, b) in code.iter().enumerate() {
        assert_eq!(
            ram.0[(st.pc + i as u16) as usize],
            *b,
            "{name}: memory untouched"
        );
    }
}

/// sst "FB 0002": initial iff1 = iff2 = 0 — the golden's flip-flops go to
/// (1, 1) in the ONE instruction. Red on the deferred-EI core (both stay 0).
#[test]
fn fb_from_disabled_enables_at_once() {
    check_case(
        "FB 0002",
        RegState {
            pc: 49635,
            sp: 5778,
            a: 39,
            f: 30,
            b: 76,
            c: 182,
            d: 108,
            e: 2,
            h: 231,
            l: 187,
            ix: 12412,
            iy: 21940,
        },
        false,
        false,
        &[0xFB],
        49636,
    );
}

/// sst "FB 0000": already enabled — stays (1, 1), pc+1.
#[test]
fn fb_from_enabled_stays_enabled() {
    check_case(
        "FB 0000",
        RegState {
            pc: 38585,
            sp: 64419,
            a: 31,
            f: 107,
            b: 37,
            c: 13,
            d: 252,
            e: 39,
            h: 211,
            l: 51,
            ix: 45735,
            iy: 26283,
        },
        true,
        true,
        &[0xFB],
        38586,
    );
}

/// sst "DD FB 0001": initial iff1 = 1, iff2 = 0 — the golden lands (1, 1)
/// and pc+2 (the prefix consumes both bytes). Red on the deferred core
/// (iff2 stays 0).
#[test]
fn dd_fb_enables_at_once() {
    check_case(
        "DD FB 0001",
        RegState {
            pc: 60910,
            sp: 14979,
            a: 126,
            f: 60,
            b: 34,
            c: 118,
            d: 99,
            e: 173,
            h: 116,
            l: 104,
            ix: 5256,
            iy: 30935,
        },
        true,
        false,
        &[0xDD, 0xFB],
        60912,
    );
}

/// sst "FD FB 0000": initial (0, 0) -> (1, 1), pc+2. Red on the deferred
/// core.
#[test]
fn fd_fb_enables_at_once() {
    check_case(
        "FD FB 0000",
        RegState {
            pc: 47937,
            sp: 61191,
            a: 17,
            f: 12,
            b: 198,
            c: 220,
            d: 173,
            e: 39,
            h: 128,
            l: 140,
            ix: 49537,
            iy: 12561,
        },
        false,
        false,
        &[0xFD, 0xFB],
        47939,
    );
}
