//! M2b — the faithful K-cursor boot pin (GOAL: "the ROM leaves that line up
//! until the first key press, which clears it, and from then on the editor
//! shows the flashing `K` cursor"). The real ROM's K path is key-gated: every
//! 5C3C bit-3 setter ("mode changed") runs only after a key (NOTES's
//! exhaustive mapping — "no-key K-at-boot is impossible on it too"), so at
//! boot 5C3C bit 5 (the copyright's `SET 5` at 0x129C, the spin blocker) is
//! set, bit 3 is clear, and no K is on screen; the first key runs the ROM's
//! own KEY_INPUT→CLS_LOWER→WAIT_KEY→ED_COPY→OUT_CURS chain and draws the
//! flashing K. No-key injection is unfaithful and removed (16565a1).

use i8080_cli::spectrum::{parse_keys, render_frame, SpectrumMachine, SP48_ROM};

/// The character code a cell shows: its eight glyph rows matched against the
/// ROM's own charset (codes 0x20-0x7F at 0x3D00 — the same ground truth
/// checks/text.py reads screenshots with); the first match, else SPACE.
fn cell_code(m: &SpectrumMachine, cx: u16, cy: u16) -> u8 {
    // GOAL's interleaved layout: three 64-row blocks, rows in 8-row groups.
    let addr = |y: u16| 0x4000u16 | ((y & 0xC0) << 5) | ((y & 0x07) << 8) | ((y & 0x38) << 2) | cx;
    for code in 0x20..0x80u8 {
        let base = 0x3D00 + usize::from(code - 0x20) * 8;
        if (0..8u16).all(|y| SP48_ROM[base + usize::from(y)] == m.bus.peek(addr(cy * 8 + y))) {
            return code;
        }
    }
    b' '
}

/// All cells showing a given character code.
fn cells_with(m: &SpectrumMachine, ch: u8) -> Vec<(u16, u16)> {
    (0..24u16)
        .flat_map(|cy| (0..32u16).map(move |cx| (cx, cy)))
        .filter(|&(cx, cy)| cell_code(m, cx, cy) == ch)
        .collect()
}

/// No key has come: the copyright line is still up at frame 200, 5C3C still
/// carries the boot state (bit 5 set — the spin blocker the first key
/// consumes; bit 3 clear — no mode change has run), and no K is on screen.
#[test]
fn no_key_boot_keeps_copyright_no_k() {
    let mut m = SpectrumMachine::new(SP48_ROM);
    for _ in 0..200 {
        m.frame();
    }
    let c = m.bus.peek(0x5C3C);
    assert_ne!(
        c & 0x20,
        0,
        "5C3C {c:#04x}: bit 5 clear at boot — the line was cleared without a key"
    );
    assert_eq!(
        c & 0x08,
        0,
        "5C3C {c:#04x}: bit 3 set at boot — K ran without a key"
    );
    assert!(
        cells_with(&m, b'K').is_empty(),
        "a K cell is on screen at boot with no key: {:?}",
        cells_with(&m, b'K')
    );
    // The bottom line is the copyright's, not the editor's: cell (0,23) is
    // one of the copyright's characters (cell_code gives SPACE for the ROM's
    // high-bit © glyph, so it must not be a K or a stray editor char).
    assert_ne!(
        cell_code(&m, 0, 23),
        b'K',
        "the bottom line starts with K: copyright gone"
    );
}

/// The first key (ENTER, the item's check's first key after the repair —
/// NOTES: a letter key echoes its keyword plus the ROM's flashing-L cursor
/// cell, M2a's QA-verified `PRINT L`; the GOAL flashing K is drawn by the
/// key-gated editor entry, proven with ENTER): the ROM's own key path clears
/// the line and draws the flashing K — visible at one phase, swapped 16
/// frames later (attr bit 7 flips every 16 frames).
#[test]
fn first_key_draws_flashing_k() {
    let dir = std::env::temp_dir().join(format!("sp-k-boot-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let keys = dir.join("keys.txt");
    std::fs::write(&keys, "150 1 press\n156 1 release\n").unwrap();
    let events = parse_keys(&keys).unwrap();
    let mut m = SpectrumMachine::new(SP48_ROM);
    for frame in 1..=200u64 {
        for ev in events.iter().filter(|e| e.frame == frame) {
            m.bus.set_key(ev.row, ev.bit, ev.pressed);
        }
        m.frame();
    }
    let k = cells_with(&m, b'K');
    assert!(!k.is_empty(), "no K on screen after the first key: {k:?}");
    // The first key consumed the boot blocker: bit 5 clear (the ROM's own
    // CLS_LOWER ran on the key path). Bit 3 is transient (set and consumed
    // per scan), so only bit 5 is pinned here.
    let c = m.bus.peek(0x5C3C);
    assert_eq!(c & 0x20, 0, "5C3C {c:#04x}: bit 5 still set after a key");
    // It flashes: the frame-200 and frame-216 pictures differ.
    assert_ne!(
        render_frame(&m.bus, 200),
        render_frame(&m.bus, 216),
        "frames 200/216 identical: the K cursor does not flash"
    );
}
