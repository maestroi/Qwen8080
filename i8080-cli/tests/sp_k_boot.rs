//! K-cursor item — the boot screen shows the ROM's own flashing K cursor with
//! no key. The ROM's K-prompt path (0x10A8→0x111D→0x18E1) is gated by TV-FLAG
//! bit 5 ("the lower part needs clearing"): WAIT_KEY (0x15D4) sets bit 3 (mode
//! changed → ED_COPY draws the cursor) only when bit 5 is clear, and the
//! copyright's `SET 5` (0x129C) leaves it set forever without a key — the real
//! machine consumes it on the first key press (KEY_INPUT→CLS_LOWER clears
//! bit 5; the next WAIT_KEY sets bit 3; ED_COPY draws the K). The boot ROM
//! flow now performs that same state transition as part of entering the
//! editor — the ROM's own CLS_LOWER (0x0D6E) consumes the copyright's
//! clear-lower flag — so the ROM's own K prompt runs and draws the K itself.

use i8080_cli::spectrum::{render_frame, SpectrumMachine, SP48_ROM};

/// The character code a cell shows: its eight glyph rows matched against the
/// ROM's own charset (codes 0x20-0x7F at 0x3D00 — the same ground truth
/// checks/text.py reads screenshots with); the first match, else SPACE.
fn cell_code(m: &SpectrumMachine, cx: u16, cy: u16) -> u8 {
    // GOAL's interleaved layout: three 64-row blocks, rows in 8-row groups.
    let addr = |y: u16| {
        0x4000u16 | ((y & 0xC0) << 5) | ((y & 0x07) << 8) | ((y & 0x38) << 2) | cx
    };
    for code in 0x20..0x80u8 {
        let base = 0x3D00 + usize::from(code - 0x20) * 8;
        if (0..8u16).all(|y| SP48_ROM[base + usize::from(y)] == m.bus.peek(addr(cy * 8 + y))) {
            return code;
        }
    }
    b' '
}

#[test]
fn k_prompt_runs_at_boot_no_keys() {
    let mut m = SpectrumMachine::new(SP48_ROM);
    for _ in 0..216 {
        m.frame();
    }
    // The ROM's own K prompt ran: a flashing (attr bit 7) cell showing 'K' —
    // the cursor the ROM drew itself.
    let mut k_cells = Vec::new();
    for cy in 0..24u16 {
        for cx in 0..32u16 {
            if m.bus.peek(0x5800 + 32 * cy + cx) & 0x80 != 0
                && cell_code(&m, cx, cy) == b'K'
            {
                k_cells.push((cx, cy));
            }
        }
    }
    assert!(
        !k_cells.is_empty(),
        "no flashing K cell at boot: the ROM's K prompt never ran"
    );
    // It flashes: the frame-200 and frame-216 pictures differ (the ink/paper
    // swap on the attr bit-7 phase), exactly the item's check.
    assert_ne!(
        render_frame(&m.bus, 200),
        render_frame(&m.bus, 216),
        "frames 200/216 identical: the K cursor does not flash"
    );
    // The spin blocker is consumed: TV-FLAG bit 5 clear (the ROM's own
    // CLS_LOWER ran), so the WAIT_KEY spin no longer skips SET 3.
    let c = m.bus.peek(0x5C3C);
    assert_eq!(c & 0x20, 0x00, "5C3C {c:#04x}: bit 5 (spin blocker) still set");
}