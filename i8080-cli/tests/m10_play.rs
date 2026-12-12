//! M10 play contract at REAL machine speed (QA re-opened M10 on these).
//!
//! Every assertion here is driven through the machine's public API with no
//! frame-budget freezes and no geometry pokes beyond what a player's keys
//! could produce, because QA's finding was that the only hit proof
//! (`m10_machine::a_hit_changes_the_score`) froze the march (FRAMEK=250) and
//! so never showed the game is winnable/losable at 60 fps:
//!
//!   * a shot aimed at a live alien must change the score while the fleet
//!     keeps marching (the old 1-row/frame bullet let the fleet walk out
//!     from under it),
//!   * the full eight-column fleet must actually be drawn (the `RRC x3`
//!     "divide by 8" is a rotate, so odd-column aliens landed at ignored
//!     video addresses — invisible, unhittable, and worth 0 points),
//!   * the ship must clear its own footprint when it moves (CLRRECT cleared
//!     rows-1 rows, leaving a growing bar trail),
//!   * the game must end and return to its start screen during normal play
//!     (the ship was invulnerable: no alien bombs, and a fleet landing takes
//!     minutes).
//!
//! Expected values come from the committed game source's documented memory
//! map (games/invaders.asm EQU table) and its screen geometry, not from this
//! program's own output.

use i8080_cli::Machine;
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
fn start_game(m: &mut Machine) {
    for _ in 0..10 {
        m.frame();
    }
    m.bus.set_inputs(0x01); // coin — port 1 bit 0
    for _ in 0..4 {
        m.frame();
    }
    m.bus.set_inputs(0x04); // 1P start — bit 2
    for _ in 0..20 {
        m.frame();
    }
}

fn score(m: &mut Machine) -> u16 {
    (m.bus.read(0x202D) as u16) | ((m.bus.read(0x202E) as u16) << 8)
}

/// Game row `gy` lives at VRAM + (63-gy)*112 (ROWTAB), one byte per cell.
fn vram_row(m: &mut Machine, gy: u16) -> Vec<u8> {
    let base = 0x2400u16 + (63 - gy) * 112;
    (0..112).map(|c| m.bus.read(base + c)).collect()
}

#[test]
fn a_shot_aimed_at_a_live_alien_changes_the_score_at_real_speed() {
    let mut m = game_machine();
    start_game(&mut m);
    // Aim at the centre of the leftmost live alien's current hit window
    // (FX+4+12*col .. FX+7+12*col) and fire — NO march freeze: the fleet
    // keeps moving while the shot is in flight, exactly as in real play.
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
    m.bus.write(0x2005, (base + 2) as u8); // SHIPC: centre of the window
    m.bus.set_inputs(0x10); // fire — port 1 bit 4
    for _ in 0..200 {
        m.frame();
        if score(&mut m) != 0 {
            return; // a hit landed while the fleet marched
        }
    }
    panic!(
        "a shot aimed at a live alien never changed the score at real speed \
         (the fleet marches out from under a 1-row/frame bullet)"
    );
}

#[test]
fn the_full_eight_column_fleet_is_drawn() {
    let mut m = game_machine();
    start_game(&mut m);
    // A fleet step erases and redraws the fleet inside one game iteration,
    // which can straddle a video-frame boundary — so sample the picture
    // until it shows the full fleet (a wave-1 march period is 12 frames;
    // 40 gives slack for a few steps) instead of one fixed frame that might
    // land mid-redraw. The rotate-bug contract is unchanged: odd columns
    // never draw at ANY fx, so they stay missing forever and still fail.
    let mut missing = Vec::new();
    for _ in 0..40 {
        let fx = m.bus.read(0x2006) as u16;
        // Fleet rows 8..=18 (three 3-row bands 4 apart). Collect lit columns.
        let mut lit_cols = [false; 112];
        for gy in 8..=18u16 {
            for (c, &v) in vram_row(&mut m, gy).iter().enumerate() {
                if v != 0 {
                    lit_cols[c] = true;
                }
            }
        }
        // Every one of the 8 alien columns (FX+4+12*col) must have lit cells.
        missing = (0..8u16)
            .filter(|&col| {
                let base = fx + 4 + 12 * col;
                !(base..base + 4).any(|c| lit_cols.get(c as usize).copied().unwrap_or(false))
            })
            .collect();
        if missing.is_empty() {
            return;
        }
        m.frame();
    }
    assert!(
        missing.is_empty(),
        "alien columns {} are never drawn (RRC x3 rotates instead of shifting \
         C/8, so odd-column aliens land at ignored video addresses)",
        missing
            .iter()
            .map(|c| c.to_string())
            .collect::<Vec<_>>()
            .join(",")
    );
}

#[test]
fn the_ship_leaves_no_trail_when_it_moves() {
    let mut m = game_machine();
    start_game(&mut m);
    // Ten left taps: the ship must erase its own footprint at every step.
    // How many cells ten taps cover depends on how the game's ~31k-cycle
    // loop iterations interleave with the machine frame (a pulse is consumed
    // by the next IN 1), so assert the ship really moved — the defect is the
    // trail it leaves, not the step count.
    let shipc0 = m.bus.read(0x2005) as usize;
    for _ in 0..10 {
        m.bus.set_inputs(0x20); // LEFT pulse
        m.frame();
    }
    let shipc = m.bus.read(0x2005) as usize;
    assert!(
        shipc0 - shipc >= 5,
        "ten left taps barely moved the ship: {shipc0} -> {shipc}"
    );
    // Row 56 (the 3-cell bar) and row 55 (the cannon) must hold ONLY the
    // ship's current cells — a trail means ERASESHIP under-clears.
    let bar = vram_row(&mut m, 56);
    let lit_bar: Vec<usize> = bar
        .iter()
        .enumerate()
        .filter(|(_, &v)| v != 0)
        .map(|(c, _)| c)
        .collect();
    assert_eq!(
        lit_bar,
        vec![shipc - 1, shipc, shipc + 1],
        "the ship's bar row must hold exactly its own 3 cells, got {lit_bar:?} \
         (a growing trail — ERASESHIP clears rows-1 rows)"
    );
    let cannon = vram_row(&mut m, 55);
    let lit_cannon: Vec<usize> = cannon
        .iter()
        .enumerate()
        .filter(|(_, &v)| v != 0)
        .map(|(c, _)| c)
        .collect();
    assert_eq!(
        lit_cannon,
        vec![shipc],
        "the cannon row must hold only the ship's cell, got {lit_cannon:?}"
    );
}

#[test]
fn the_game_ends_and_returns_to_the_start_screen_during_normal_play() {
    let mut m = game_machine();
    start_game(&mut m);
    // A stationary ship: alien bombs must make it lose ships, and after the
    // last one the game must blink GAME OVER and return to the title screen
    // (STATE 0). No keys, no freezes — pure real-speed play.
    let mut lost_a_life = false;
    let mut ended = false;
    for _ in 0..1000 {
        m.frame();
        if m.bus.read(0x2004) < 3 {
            lost_a_life = true;
        }
        if m.bus.read(0x2002) == 0 {
            ended = true;
            break;
        }
    }
    assert!(
        lost_a_life,
        "the ship never lost a life during normal play — it is invulnerable \
         (no alien bombs; a fleet landing takes minutes)"
    );
    assert!(
        ended,
        "the game never returned to the start screen (STATE stayed playing)"
    );
}
