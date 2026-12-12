//! M10 integration tests: the game plays — driven headless through the
//! machine, no terminal. Every expected value comes from the committed game
//! source's documented memory map (games/invaders.asm EQU table: STATE 2002h,
//! CREDIT 2003h, LIVES 2004h, SHIPC 2005h, FX 2006h, FY 2007h, FRAMEK 2009h,
//! ALIVE 2010h, SCORE 202Dh) and GOAL.md's port-1 bit layout (bit 0 coin,
//! bit 2 1P start, bit 4 fire, bits 5/6 left/right).
//!
//! The upright-picture assertions double as the ground truth for the video
//! orientation: the game draws its title/score at its row 0 and its ship at
//! rows 55-56, and GOAL.md puts video byte 2400 at the lower-left — so the
//! rendered grid must show the score at the TOP and the ship at the BOTTOM.

use i8080_cli::{render_grid, Machine};
use i8080_core::Bus;

fn game_machine() -> Machine {
    let src = std::fs::read_to_string("../games/invaders.asm")
        .unwrap_or_else(|e| panic!("games/invaders.asm must be committed: {e}"));
    let rom = i8080_asm::assemble(&src, 0x0000).unwrap_or_else(|e| {
        panic!(
            "games/invaders.asm must assemble: line {}: {}",
            e.line, e.msg
        )
    });
    Machine::new(&rom)
}

/// C adds a credit, 1 (with a credit) starts — the game's own attract rules.
/// Boot costs ~15 frames (the game clears all 7168 video bytes — ~6 frames —
/// and draws the 7-row title text — ~9 — before its first IN 1), and a port-1
/// pulse survives until the next IN 1, so the slack only has to span boot
/// plus one poll of the title loop (~3 frames).
fn start_game(m: &mut Machine) {
    for _ in 0..16 {
        m.frame();
    }
    m.bus.set_inputs(0x01); // coin — port 1 bit 0 (GOAL.md)
    for _ in 0..8 {
        m.frame();
    }
    m.bus.set_inputs(0x04); // 1P start — bit 2
    for _ in 0..20 {
        m.frame();
    }
}

#[test]
fn coin_then_start_reaches_the_playing_state() {
    let mut m = game_machine();
    for _ in 0..16 {
        m.frame();
    }
    assert_eq!(m.bus.read(0x2002), 0, "power-on sits on the title screen");
    m.bus.set_inputs(0x01); // coin
    for _ in 0..8 {
        m.frame();
    }
    assert_eq!(m.bus.read(0x2003), 1, "C adds one credit");
    m.bus.set_inputs(0x04); // 1P start
    for _ in 0..20 {
        m.frame();
    }
    assert_eq!(m.bus.read(0x2002), 1, "1 starts the game");
    assert_eq!(m.bus.read(0x2003), 0, "the credit is spent");
    assert_eq!(m.bus.read(0x2004), 3, "three ships");
    assert_eq!(m.bus.read(0x2005), 56, "the ship starts near the centre");
}

#[test]
fn the_picture_is_upright_ship_at_the_bottom_fleet_and_score_at_the_top() {
    let mut m = game_machine();
    start_game(&mut m);
    let grid = render_grid(&m.bus);
    // A blank braille cell (U+2800, no dots) is "not drawn"; anything else
    // lights at least one of the cell's 8 pixels.
    let lit = |row: usize| grid[row].iter().any(|&c| c != '\u{2800}');
    assert!(lit(0), "the score line (game row 0) must render at the TOP");
    assert!(
        (4..20).any(&lit),
        "the fleet (game rows 8-16) must render near the top"
    );
    assert!(
        (50..64).any(&lit),
        "the ship (game rows 55-56) must render at the BOTTOM"
    );
}

#[test]
fn the_fleet_marches_on_its_own() {
    let mut m = game_machine();
    start_game(&mut m);
    let snap = |m: &mut Machine| -> Vec<u8> { (0x2400..=0x3FFF).map(|a| m.bus.read(a)).collect() };
    let before = snap(&mut m);
    for _ in 0..40 {
        m.frame();
    }
    let after = snap(&mut m);
    assert_ne!(
        before, after,
        "the fleet never moved in 40 frames (wave 1 steps every 12)"
    );
}

#[test]
fn a_hit_changes_the_score() {
    let mut m = game_machine();
    start_game(&mut m);
    // Freeze the fleet's march (FRAMEK counts down once per frame; 250 frames
    // of slack) so the shot lands on a known geometry, then aim the ship at
    // the leftmost alive alien column: the hit window is
    // FX+4+12*col .. FX+7+12*col (BULMOVE), so base+2 is dead centre.
    let fx = m.bus.read(0x2006);
    let fy = m.bus.read(0x2007);
    let mut col0 = None;
    for c in 0..24u16 {
        if m.bus.read(0x2010 + c) == 1 {
            col0 = Some(c & 7);
            break;
        }
    }
    let col0 = col0.expect("the fleet must have a live alien");
    assert_eq!(fy, 8, "wave 1 starts its fleet at row 8");
    let base = fx as u16 + 4 + 12 * col0;
    m.bus.write(0x2009, 250); // FRAMEK: no fleet step during the shot
    m.bus.write(0x2005, (base + 2) as u8); // SHIPC: centre of the hit window
    m.bus.set_inputs(0x10); // fire — port 1 bit 4
    for _ in 0..120 {
        m.frame();
        if m.bus.read(0x202D) != 0 || m.bus.read(0x202E) != 0 {
            break;
        }
    }
    assert_ne!(
        m.bus.read(0x202D) | m.bus.read(0x202E),
        0,
        "a shot aligned with a live alien never changed the score"
    );
}
