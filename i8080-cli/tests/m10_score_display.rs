//! M10: the score must be OBSERVABLE — after a hit at real machine speed the
//! score HUD in video RAM must change and show the score.
//!
//! QA re-opened M10 because "enemies can be hit, the score changes" was not
//! observable: hits land (SCORE in work RAM changes) but the HUD bytes never
//! moved — DRAWDIGITS divided a clobbered HL (the DIGBUF pointer 2033h) for
//! digits 2-4, so the garble it redrew was constant. These tests take the
//! expected pixels from the committed game source's own FONT table and its
//! documented layout (score digits row 0, cols 1/5/9/13, five 5x7 cell
//! glyphs) — reference material, not this program's output.
use i8080_cli::Machine;
use i8080_core::Bus;

fn game_source() -> String {
    std::fs::read_to_string("../games/invaders.asm")
        .unwrap_or_else(|e| panic!("games/invaders.asm must be committed: {e}"))
}

fn game_machine() -> Machine {
    let rom = i8080_asm::assemble(&game_source(), 0x0000).unwrap_or_else(|e| {
        panic!(
            "games/invaders.asm must assemble: line {}: {}",
            e.line, e.msg
        )
    });
    Machine::new(&rom)
}

/// The FONT table from the committed source: 37 glyphs x 7 row bytes,
/// glyph 1-10 = '0'-'9' (DTEXT maps a digit char to font glyph char-47).
fn parse_font() -> Vec<Vec<u8>> {
    let mut bytes: Vec<u8> = Vec::new();
    let mut in_font = false;
    for line in game_source().lines() {
        let t = line.trim();
        if t.starts_with("FONT:") {
            in_font = true;
        } else if in_font && !t.starts_with("DB") {
            break;
        }
        if !in_font {
            continue;
        }
        let body = match t.split_once("DB") {
            Some((_, r)) => r,
            None => continue,
        };
        let body = body.split(';').next().unwrap_or("");
        for tok in body.split(',').map(str::trim).filter(|t| !t.is_empty()) {
            let v = if let Some(h) = tok.strip_suffix(['H', 'h']) {
                u8::from_str_radix(h, 16).unwrap_or_else(|e| panic!("bad font byte {tok}: {e}"))
            } else {
                tok.parse::<u8>()
                    .unwrap_or_else(|e| panic!("bad font byte {tok}: {e}"))
            };
            bytes.push(v);
        }
    }
    assert_eq!(bytes.len(), 259, "FONT must hold 37 glyphs x 7 row bytes");
    bytes.chunks(7).map(|g| g.to_vec()).collect()
}

/// The HUD exactly as DRAWDIGITS must draw it: four digits at cols 1/5/9/13,
/// each a 5x7 cell glyph (bit i = cell i), display capped at 9999.
fn expected_hud(score: u16, font: &[Vec<u8>]) -> Vec<Vec<u8>> {
    let capped = score.min(9999);
    let digits = [
        capped / 1000 % 10,
        capped / 100 % 10,
        capped / 10 % 10,
        capped % 10,
    ];
    let cols = [1usize, 5, 9, 13];
    let mut g = vec![vec![0u8; 18]; 7];
    for (i, d) in digits.iter().enumerate() {
        let glyph = &font[*d as usize + 1];
        for row in 0..7 {
            for bit in 0..5 {
                if glyph[row] & (1 << bit) != 0 {
                    g[row][cols[i] + bit] = 0xFF;
                }
            }
        }
    }
    g
}

/// Game rows 0-6, cols 0-17 of video RAM (the score HUD), upright.
fn hud(m: &mut Machine) -> Vec<Vec<u8>> {
    (0..7u16)
        .map(|gy| {
            let base = 0x2400 + (63 - gy) * 112;
            (0..18u16).map(|c| m.bus.read(base + c)).collect()
        })
        .collect()
}

fn art(g: &[Vec<u8>]) -> String {
    g.iter()
        .map(|row| {
            row.iter()
                .map(|&v| if v != 0 { '#' } else { '.' })
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn score(m: &mut Machine) -> u16 {
    (m.bus.read(0x202D) as u16) | ((m.bus.read(0x202E) as u16) << 8)
}

/// C adds a credit, 1 (with a credit) starts — the game's own attract rules.
fn start_game(m: &mut Machine) {
    for _ in 0..10 {
        m.frame();
    }
    m.bus.set_inputs(0x01);
    for _ in 0..4 {
        m.frame();
    }
    m.bus.set_inputs(0x04);
    for _ in 0..20 {
        m.frame();
    }
}

#[test]
fn the_score_hud_shows_0000_at_game_start() {
    let mut m = game_machine();
    let font = parse_font();
    start_game(&mut m);
    let got = hud(&mut m);
    let want = expected_hud(0, &font);
    assert!(
        got == want,
        "the score HUD must show 0000 at game start.\n got:\n{}\nwant:\n{}",
        art(&got),
        art(&want)
    );
}

#[test]
fn the_score_hud_changes_and_shows_the_score_after_a_hit_at_real_speed() {
    let mut m = game_machine();
    let font = parse_font();
    start_game(&mut m);
    let before = hud(&mut m);
    // Aim at the centre of the leftmost live alien's hit window and fire —
    // the fleet keeps marching (no freeze), exactly as in real play.
    let fx = m.bus.read(0x2006);
    let mut col0 = None;
    for c in 0..24u16 {
        if m.bus.read(0x2010 + c) == 1 {
            col0 = Some(c & 7);
            break;
        }
    }
    let base = fx as u16 + 4 + 12 * col0.expect("the fleet must have a live alien");
    m.bus.write(0x2005, (base + 2) as u8);
    m.bus.set_inputs(0x10);
    let mut hit = false;
    for _ in 0..200 {
        m.frame();
        if score(&mut m) != 0 {
            hit = true;
            break;
        }
    }
    assert!(
        hit,
        "a shot aimed at a live alien never changed the score at real speed"
    );
    // Let the redraw settle (the hit frame's DRAWDIGITS is done within the
    // frame; two more frames guard against a straddled redraw).
    for _ in 0..2 {
        m.frame();
    }
    let s = score(&mut m);
    let after = hud(&mut m);
    assert!(
        after != before,
        "the score HUD bytes did not change after a hit — the score is not \
         observable (DRAWDIGITS redraws a constant garble)"
    );
    let want = expected_hud(s, &font);
    assert!(
        after == want,
        "the score HUD must show {s:04} after the hit.\n got:\n{}\nwant:\n{}",
        art(&after),
        art(&want)
    );
}
