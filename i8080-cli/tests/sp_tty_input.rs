//! tty text-input item — two behaviours the real-terminal play needs:
//!
//! 1. A program whose first key comes before the K-prompt frame (120) is
//!    stored and run. The boot K-prompt step stands in for the real
//!    machine's first-key transition (the ROM's own CLS_LOWER consumes the
//!    copyright's clear-lower flag); the real machine performs that
//!    transition exactly once, on the first key, through the ROM's own key
//!    path — so the step must skip once a key has been seen. Without the
//!    guard the second transition leaves the editor in a state where RUN's
//!    report never prints (observed on the pre-fix code: the early-key run
//!    of `10 PRINT "HELLO"` ENTER RUN ENTER printed HELLO but no
//!    `0 OK, 10:1` — the machine's own report, not this program's output).
//! 2. The tty session is paced at the real machine's rate — one frame per
//!    19.968 ms (GOAL "Facts about the target": 69888 T-states a frame at
//!    3.5 MHz, 50.08 frames a second) — so the screen is watchable: an
//!    unpaced session runs the copyright window (frames 0-120) past in
//!    milliseconds, and no terminal can see it.
//!
//! Ground truth: the ROM's own verdict report `0 OK, 10:1` (GOAL success 1)
//! and the program's own output `HELLO`, read out of the screen with the
//! ROM's charset (the same ground truth checks/text.py reads screenshots
//! with) — never this program's own rendering.

use std::time::Instant;

use i8080_cli::spectrum::{parse_keys, typed_chords, FramePacer, SpectrumMachine, SP48_ROM};

/// The character code a cell shows: its eight glyph rows matched against the
/// ROM's own charset (codes 0x20-0x7F at 0x3D00 — sp_k_boot.rs's reader,
/// the same ground truth checks/text.py uses); no match, SPACE.
fn cell_code(m: &SpectrumMachine, cx: u16, cy: u16) -> u8 {
    let addr = |y: u16| 0x4000u16 | ((y & 0xC0) << 5) | ((y & 0x07) << 8) | ((y & 0x38) << 2) | cx;
    for code in 0x20..0x80u8 {
        let base = 0x3D00 + usize::from(code - 0x20) * 8;
        if (0..8u16).all(|y| SP48_ROM[base + usize::from(y)] == m.bus.peek(addr(cy * 8 + y))) {
            return code;
        }
    }
    b' '
}

fn screen_text(m: &SpectrumMachine) -> String {
    let mut out = String::new();
    for cy in 0..24u16 {
        for cx in 0..32u16 {
            out.push(cell_code(m, cx, cy) as char);
        }
        out.push('\n');
    }
    out
}

#[test]
fn typed_program_survives_early_keys() {
    // The program sp02 types, first key at frame 90 — after the copyright is
    // fully printed (~frame 78) and before the K-prompt frame 120, the shape
    // a real terminal gives (the person types as soon as the screen is up):
    // `10 PRINT "HELLO"` ENTER, `RUN` ENTER. The keys are the project's own
    // keys.txt encoding (parse_keys), read through the same set-before-frame
    // cadence as the headless run.
    let dir = std::env::temp_dir().join(format!("sp-tty-input-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let keys = dir.join("keys.txt");
    std::fs::write(
        &keys,
        "90 1 press\n100 1 release\n110 0 press\n120 0 release\n130 p press\n140 p release\n150 space press\n160 space release\n170 symbol press\n180 p press\n190 p release\n200 symbol release\n210 caps+h press\n220 caps+h release\n230 caps+e press\n240 caps+e release\n250 caps+l press\n260 caps+l release\n270 caps+l press\n280 caps+l release\n290 caps+o press\n300 caps+o release\n310 symbol press\n320 p press\n330 p release\n340 symbol release\n350 enter press\n360 enter release\n370 r press\n380 r release\n390 enter press\n400 enter release\n",
    )
    .unwrap();
    let events = parse_keys(&keys).unwrap();
    let mut m = SpectrumMachine::new(SP48_ROM);
    for frame in 1..=600u64 {
        for ev in events.iter().filter(|e| e.frame == frame) {
            m.bus.set_key(ev.row, ev.bit, ev.pressed);
        }
        m.frame();
    }
    let text = screen_text(&m);
    assert!(text.contains("HELLO"), "no HELLO on screen:\n{text}");
    assert!(
        text.contains("0 OK, 10:1"),
        "no '0 OK, 10:1' report (the line did not store/run):\n{text}"
    );
}

#[test]
fn space_types_as_space() {
    // SPACE the SPACE key (7,0): the old typed_chords had no `" "` arm, so a
    // typed SPACE returned None and was silently dropped — the program lost
    // the spaces around PRINT (`10PRINT"HELLO"`), which the ROM's editor then
    // garbles. The GOAL shape `10 PRINT "HELLO"` needs the typed SPACE to
    // reach the ROM as SPACE.
    assert_eq!(typed_chords(' '), Some(vec![(7, 0)]));
}

#[test]
fn tty_paces_at_fifty_hz() {
    let start = Instant::now();
    let mut pacer = FramePacer::new();
    pacer.wait();
    pacer.wait();
    let ms = start.elapsed().as_millis();
    // Two frames at the real machine's rate: 2 x 19.968 ms = 39.9 ms. An
    // unpaced session runs the two frames in ~0 ms (the screen races past
    // thousands of frames a second — unreadable, unwatchable); 35 ms keeps
    // the assertion clear of sleep-granularity slack while failing it.
    assert!(
        ms >= 35,
        "two tty frames took {ms} ms: the session is not paced at 50 Hz"
    );
}
