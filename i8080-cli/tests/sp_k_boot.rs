//! K-cursor item — mechanism characterization. The ROM's own K-prompt path
//! (0x10A8→0x111D→0x18E1) is key-gated: it runs only once the keyboard scan
//! finds a key (5C3B bit5 → the spin's 0x10A8 key dispatch sets 5C3C bit3 →
//! 0x111D draws the K). At boot, with no key, the boot tail's spin (0x15D4)
//! blocks it: 0x129C sets 5C3C bit5, the spin's `BIT 5` skips `SET 3`
//! (0x15DA), so 0x10A8's `BIT 3` stays clear and 0x111D never runs. This
//! pins that faithful boot state — the item's check gives no key, so the K
//! is never drawn at boot (see NOTES).

use i8080_cli::spectrum::{SpectrumMachine, SP48_ROM};

#[test]
fn k_prompt_path_is_key_gated_at_boot() {
    let mut m = SpectrumMachine::new(SP48_ROM);
    for _ in 0..200 {
        m.frame();
    }
    // 5C3C: bit5 set (the spin skips SET 3), bit3 clear (K path not run).
    let c = m.bus.peek(0x5C3C);
    assert_eq!(c & 0x20, 0x20, "5C3C {c:#04x}: bit5 (spin block) not set");
    assert_eq!(
        c & 0x08,
        0x00,
        "5C3C {c:#04x}: bit3 (K path) unexpectedly set"
    );
    // The K cell (28,23) flash bit clear — the K was not drawn.
    let attr = m.bus.peek(0x5800 + 32 * 23 + 28);
    assert_eq!(attr & 0x80, 0x00, "K cell attr {attr:#04x}: flash bit set");
}
