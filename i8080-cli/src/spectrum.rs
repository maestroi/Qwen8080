//! M1 — the ZX Spectrum 48K machine: the SpectrumBus on the Z80 core, the
//! frame driver (one IM1 interrupt per 69888-T-state frame), the headless
//! run and the picture: the 256x192 screen with its 48px border as a
//! 352x288 RGB PNG (48K reference: "the border is 48 pixels wide at each
//! side"). The ROM is committed (roms/48.rom, Amstrad's terms in
//! LICENSES.md and roms/README.copyright) and embedded here.

use std::path::Path;

use std::io::Write;

use i8080_core::{Bus, Cpu, CpuKind, RegState, SpectrumBus, SP_FRAME_TSTATES};

use crate::tape_feed::{BlockSpec, TapeFeed};

/// The 48K ROM (Fuse's `roms/48.rom`, committed; SHA-256
/// d55daa439b673b0e3f5897f99ac37ecb45f974d1862b4dadb85dec34af99cb42,
/// GOAL "Facts about the target").
pub const SP48_ROM: &[u8] = include_bytes!("../../roms/48.rom");

/// Picture geometry: the 256x192 screen inside a 48px border on every side
/// (48K reference: "the border is 48 pixels wide at each side") = 352x288,
/// the screen at (48, 48).
pub const FRAME_W: u32 = 352;
pub const FRAME_H: u32 = 288;
pub const BORDER: u32 = 48;

/// Spectrum's colours 0-7 (GOAL: black, blue, red, magenta, green, cyan,
/// yellow, white) and their bright forms (bright makes both colours
/// brighter; bright black is still black). The 215/255 pair is the palette
/// checks/px.py's green probe pins (0 215 0).
const PALETTE: [(u8, u8, u8); 8] = [
    (0, 0, 0),
    (0, 0, 215),
    (215, 0, 0),
    (215, 0, 215),
    (0, 215, 0),
    (0, 215, 215),
    (215, 215, 0),
    (215, 215, 215),
];
const PALETTE_BRIGHT: [(u8, u8, u8); 8] = [
    (0, 0, 0),
    (0, 0, 255),
    (255, 0, 0),
    (255, 0, 255),
    (0, 255, 0),
    (0, 255, 255),
    (255, 255, 0),
    (255, 255, 255),
];

/// The Spectrum machine: a Z80 (the ROM's own core) + SpectrumBus, paced a
/// frame at a time with the ULA's one interrupt per frame served when the
/// program has them enabled.
pub struct SpectrumMachine {
    pub cpu: Cpu,
    pub bus: SpectrumBus,
    /// M3a-2: the tape waveform fed to EAR (IN 0xFE bit 6) during the run, if
    /// a tape was given. Driven a step at a time by `run_budget` (the level at
    /// each step's T-state), so the ROM's own loader decodes it.
    pub ear_feed: Option<TapeFeed>,
}

impl SpectrumMachine {
    /// A machine with `rom` at 0000h, as after power-on.
    pub fn new(rom: &[u8]) -> SpectrumMachine {
        SpectrumMachine {
            cpu: Cpu::with_kind(CpuKind::Z80),
            bus: SpectrumBus::new(rom),
            ear_feed: None,
        }
    }

    /// Attach a tape waveform anchored at machine T-state `start` (the EAR is
    /// fed from it during `run_budget`).
    pub fn set_ear_feed(&mut self, feed: TapeFeed) {
        self.ear_feed = Some(feed);
    }

    /// Step until `cycles` T-states have been consumed, serving the ULA's
    /// frame interrupt (IM1, the floating-bus vector 0FFh — ZEsarUX ula.c:60:
    /// during INTA the ULA floats the data bus, so the CPU reads 0xFF; the
    /// vector only rides IM 0/IM 2, IM 1 still jumps to 0038h) when IFF1 is
    /// on: the bus queues
    /// the request, `request_irq` raises the CPU's line and `service_irq`
    /// accepts it (clearing IFF1, as the hardware does). With a tape attached
    /// (`ear_feed`), EAR is set to the waveform's level at each step's
    /// T-state before the step, so the ROM's loader reads it.
    pub fn run_budget(&mut self, cycles: u64) {
        let start = self.cpu.cycles();
        while self.cpu.cycles().wrapping_sub(start) < cycles {
            if let Some(feed) = self.ear_feed.as_mut() {
                let level = feed.ear_at(self.cpu.cycles());
                self.bus.set_ear(level);
            }
            if self.cpu.int_enabled() && self.bus.take_irq().is_some() {
                self.cpu.request_irq(0xff);
                self.cpu.service_irq(&mut self.bus);
                self.bus.note_cycles(self.cpu.cycles());
                continue;
            }
            self.cpu.step(&mut self.bus);
            self.bus.note_cycles(self.cpu.cycles());
        }
    }

    /// One video frame: 69888 T-states (GOAL "Facts about the target").
    pub fn frame(&mut self) {
        self.run_budget(SP_FRAME_TSTATES);
    }
}

/// The screen byte of pixel row `y` (0-191), byte column `x` (0-31):
/// GOAL's interleaved layout — three 64-row blocks, rows interleaved in
/// 8-row groups.
fn screen_addr(x: u16, y: u16) -> u16 {
    0x4000 | ((y & 0xC0) << 5) | ((y & 0x07) << 8) | ((y & 0x38) << 2) | x
}

/// The machine's picture: 352x288 RGB, row-major — the 256x192 screen (GOAL
/// layout: the display file holds one pre-rendered glyph row per pixel row /
/// byte column — the ROM's printer writes the charset bytes it fetches
/// straight there — so a display byte's bits are the scanline's pixels;
/// attributes at 0x5800: paper = bits 3-5, ink = bits 0-2, bright = bit 6,
/// flash = bit 7) inside the border colour. A flashing cell (attr bit 7)
/// swaps ink and paper every 16 frames — the tty redraw's semantics
/// (`redraw` below), so the headless picture flashes the ROM's own K cursor.
pub fn render_frame(bus: &SpectrumBus, frame: u64) -> Vec<u8> {
    let flash = (frame / 16) % 2 == 1;
    let mut out = vec![0u8; (FRAME_W * FRAME_H * 3) as usize];
    let brd = PALETTE[bus.border() as usize];
    let brd3 = [brd.0, brd.1, brd.2];
    for px in out.chunks_mut(3) {
        px.copy_from_slice(&brd3);
    }
    for cy in 0..24u16 {
        for cx in 0..32u16 {
            let attr = bus.peek(0x5800 + 32 * cy + cx);
            let bright = attr & 0x40 != 0;
            let mut paper =
                if bright { PALETTE_BRIGHT } else { PALETTE }[usize::from((attr >> 3) & 7)];
            let mut ink = if bright { PALETTE_BRIGHT } else { PALETTE }[usize::from(attr & 7)];
            if attr & 0x80 != 0 && flash {
                std::mem::swap(&mut ink, &mut paper);
            }
            for row in 0..8u16 {
                let y = cy * 8 + row;
                // This scanline's pre-rendered glyph row: its bits are the
                // pixels (bit 7 = leftmost).
                let g = bus.peek(screen_addr(cx, y));
                for dx in 0..8u16 {
                    let on = (g >> (7 - u32::from(dx))) & 1 != 0;
                    let (r, gg, b) = if on { ink } else { paper };
                    let idx = ((BORDER + u32::from(y)) * FRAME_W
                        + BORDER
                        + u32::from(cx) * 8
                        + u32::from(dx)) as usize
                        * 3;
                    out[idx..idx + 3].copy_from_slice(&[r, gg, b]);
                }
            }
        }
    }
    out
}

/// The tty's coloured text-block picture: the 256x192 screen as a grid of
/// 64x24 cells, each cell 4 pixels wide and 8 tall, drawn as one block glyph
/// (quadrant/half/full) in the cell's attribute ink/paper — the same pixels
/// and flash rule [`render_frame`] uses for the headless screenshot.
pub const BLOCK_COLS: usize = 64;
pub const BLOCK_ROWS: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockCell {
    pub glyph: char,
    /// The colour after the flash swap (attr bit 7 on frame/16 odd).
    pub ink: u8,
    pub paper: u8,
    pub bright: bool,
}

pub fn block_grid(bus: &SpectrumBus, frame: u64) -> Vec<BlockCell> {
    let flash = (frame / 16) % 2 == 1;
    let mut out = vec![
        BlockCell {
            glyph: ' ',
            ink: 0,
            paper: 0,
            bright: false,
        };
        BLOCK_COLS * BLOCK_ROWS
    ];
    for cy in 0..BLOCK_ROWS {
        for cx in 0..BLOCK_COLS {
            let x0 = (cx as u16) * 4;
            let y0 = (cy as u16) * 8;
            let attr = bus.peek(0x5800 + 32 * (y0 / 8) + x0 / 8);
            let mut ink = attr & 7;
            let mut paper = (attr >> 3) & 7;
            if attr & 0x80 != 0 && flash {
                std::mem::swap(&mut ink, &mut paper);
            }
            // Quadrant mask: TL=1 TR=2 BL=4 BR=8 — a cell's pixels are the
            // bitmap's (bit 1 = ink), the top half rows 0-3, the bottom 4-7,
            // the left half columns 0-1, the right 2-3.
            let mut mask = 0u8;
            // screen_addr takes the BYTE column (0-31): the cell's pixel
            // column x0 sits in byte column x0/8, its first pixel at bit
            // 7-(x0%8) (x0%8 is 0 or 4 — a cell never straddles two bytes).
            let base = u32::from(x0 & 7);
            for dy in 0..8u16 {
                let g = bus.peek(screen_addr(x0 >> 3, y0 + dy));
                for dx in 0..4u16 {
                    if (g >> (7 - base - u32::from(dx))) & 1 == 0 {
                        continue;
                    }
                    mask |= match (dy < 4, dx < 2) {
                        (true, true) => 1,
                        (true, false) => 2,
                        (false, true) => 4,
                        (false, false) => 8,
                    };
                }
            }
            out[cy * BLOCK_COLS + cx] = BlockCell {
                glyph: block_glyph(mask),
                ink,
                paper,
                bright: attr & 0x40 != 0,
            };
        }
    }
    out
}

/// The block glyph for a cell's quadrant mask (Unicode names verified).
fn block_glyph(mask: u8) -> char {
    match mask {
        0 => ' ',
        1 => '\u{2598}',  // quadrant upper left
        2 => '\u{259d}',  // quadrant upper right
        4 => '\u{2596}',  // quadrant lower left
        8 => '\u{2597}',  // quadrant lower right
        3 => '\u{2580}',  // upper half block
        12 => '\u{2584}', // lower half block
        5 => '\u{258c}',  // left half block
        10 => '\u{2590}', // right half block
        15 => '\u{2588}', // full block
        9 => '\u{259a}',  // upper left + lower right
        6 => '\u{259e}',  // upper right + lower left
        7 => '\u{259b}',  // all but lower right
        11 => '\u{259c}', // all but lower left
        13 => '\u{2599}', // all but upper left
        _ => '\u{259f}',  // all but upper right
    }
}

/// A terminal key the machine itself acts on, not a Spectrum matrix key the
/// keyboard scan sees (GOAL "How a person uses it": F2 saves a .z80
/// snapshot).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostKey {
    /// F2 — save the running machine as a .z80 (version 1) snapshot.
    Save,
}

/// One scripted key event from a keys.txt file: `<frame> <key> <press|
/// release>` — a key stays pressed until its release (the terminal's
/// auto-repeat holds it down, GOAL "Conventions"). A chord key expands to
/// one event per key, modifier first. `host` carries a terminal key the
/// machine intercepts (F2); a matrix key leaves it `None`.
#[derive(Debug)]
pub struct KeyEvent {
    pub frame: u64,
    pub row: u8,
    pub bit: u8,
    pub pressed: bool,
    pub host: Option<HostKey>,
}

/// Frames a chord stays held (M2, GOAL "Conventions"): the sp02 cadence's
/// ten — long enough for the ROM to scan it once, short enough that its
/// auto-repeat never re-types it (M2a: a 60-frame hold typed `PRINT` five
/// times; ten is what the headless keys file proves).
const HOLD_FRAMES: u64 = 10;
/// Frames between one chord's release and the next chord's press (sp02's cadence).
const GAP_FRAMES: u64 = 10;
/// Frames of no typing after which a buffered word flushes (the tty's idle
/// flush): long enough that a word typed at a normal speed is never split,
/// short enough that a paused keyword appears without waiting for a key.
const IDLE_FRAMES: u64 = 25;

/// The word→keyword-key map: the ROM's own K-mode expansion, probed out of
/// the committed ROM (a NEW, b BORDER, c CONTINUE, d DIM, e REM, f FOR,
/// g GO TO, h GO SUB, i INPUT, j LOAD, k LIST, l LET, m PAUSE, n NEXT,
/// o POKE, p PRINT, q PLOT, r RUN, s SAVE, t RANDOMIZE, u IF, v CLS,
/// w DRAW, x CLEAR, y RETURN, z COPY — NOTES M2's K-mode probes). A word
/// typed in K mode that is one of these reaches the ROM as the ROM's own
/// key sequence for it — the keyword's key — with the rest of the word
/// swallowed, so `PRINT` typed letter by letter enters the PRINT keyword
/// with no `RINT` garbage.
fn keyword_key(word: &str) -> Option<&'static str> {
    Some(match word {
        "NEW" => "a",
        "BORDER" => "b",
        "CONTINUE" => "c",
        "DIM" => "d",
        "REM" => "e",
        "FOR" => "f",
        "GOTO" => "g",
        "GOSUB" => "h",
        "INPUT" => "i",
        "LOAD" => "j",
        "LIST" => "k",
        "LET" => "l",
        "PAUSE" => "m",
        "NEXT" => "n",
        "POKE" => "o",
        "PRINT" => "p",
        "PLOT" => "q",
        "RUN" => "r",
        "SAVE" => "s",
        "RANDOMIZE" => "t",
        "IF" => "u",
        "CLS" => "v",
        "DRAW" => "w",
        "CLEAR" => "x",
        "RETURN" => "y",
        "COPY" => "z",
        _ => return None,
    })
}

/// The first key sent enters the editor, which starts in K mode: the tty's
/// model of the K-mode state it presents to the ROM (the editor's K cursor).
fn note_first_key(entered: &mut bool, k_mode: &mut bool) {
    if !*entered {
        *entered = true;
        *k_mode = true;
    }
}

/// Flush the buffered word: in K mode a keyword word is sent as the ROM's
/// own key sequence for it — the keyword's key, and the model's K mode
/// clears (the ROM exits K mode on a keyword); anything else is sent as
/// typed (upper-case the CAPS SHIFT chord, lower-case the plain key), the
/// model's K mode unchanged.
fn flush_word(
    word: &mut Vec<char>,
    queue: &mut std::collections::VecDeque<Vec<(u8, u8)>>,
    entered: &mut bool,
    k_mode: &mut bool,
) {
    note_first_key(entered, k_mode);
    if word.is_empty() {
        return;
    }
    let up: String = word.iter().collect::<String>().to_ascii_uppercase();
    if *k_mode {
        if let Some(key) = keyword_key(&up).and_then(key_pos) {
            queue.push_back(vec![key]);
            *k_mode = false;
            word.clear();
            return;
        }
    }
    for &c in word.iter() {
        if let Some(chords) = typed_chords(c) {
            queue.push_back(chords);
        }
    }
    word.clear();
}

/// A terminal character to the Spectrum keys that print it (GOAL
/// "Conventions"): letters, digits and SPACE the keys of the same name, an
/// upper-case letter the CAPS SHIFT chord, `"` the SYMBOL SHIFT+P chord.
pub fn typed_chords(c: char) -> Option<Vec<(u8, u8)>> {
    Some(match c {
        'a'..='z' | '0'..='9' | ' ' => vec![key_pos(&c.to_string())?],
        'A'..='Z' => vec![(0, 0), key_pos(&c.to_lowercase().to_string())?],
        '"' => vec![(7, 1), (5, 0)],
        _ => return None,
    })
}

/// The character code a cell shows: its eight glyph rows matched against the
/// ROM's own charset (codes 0x20-0x7F at 0x3D00 — the same ground truth
/// checks/text.py reads screenshots with); the first match, else SPACE.
fn cell_code(bus: &SpectrumBus, rom: &[u8], cx: u16, cy: u16) -> u8 {
    for code in 0x20..0x80u8 {
        let base = 0x3D00 + usize::from(code - 0x20) * 8;
        let mut hit = true;
        for y in 0..8u16 {
            if rom[base + usize::from(y)] != bus.peek(screen_addr(cx, cy * 8 + y)) {
                hit = false;
                break;
            }
        }
        if hit {
            return code;
        }
    }
    b' '
}

/// The Spectrum key map (GOAL "Facts about the target"): half-row (0 = A8
/// ... 7 = A15) and bit (0 first). Letters and digits are the keys of the
/// same name; CAPS SHIFT and SYMBOL SHIFT are the shift keys; ENTER and
/// SPACE the same-named keys.
fn key_pos(name: &str) -> Option<(u8, u8)> {
    let n = name.to_ascii_lowercase();
    let pos = match n.as_str() {
        "caps" | "caps shift" | "shift" => (0, 0),
        "z" => (0, 1),
        "x" => (0, 2),
        "c" => (0, 3),
        "v" => (0, 4),
        "a" => (1, 0),
        "s" => (1, 1),
        "d" => (1, 2),
        "f" => (1, 3),
        "g" => (1, 4),
        "q" => (2, 0),
        "w" => (2, 1),
        "e" => (2, 2),
        "r" => (2, 3),
        "t" => (2, 4),
        "1" => (3, 0),
        "2" => (3, 1),
        "3" => (3, 2),
        "4" => (3, 3),
        "5" => (3, 4),
        "0" => (4, 0),
        "9" => (4, 1),
        "8" => (4, 2),
        "7" => (4, 3),
        "6" => (4, 4),
        "p" => (5, 0),
        "o" => (5, 1),
        "i" => (5, 2),
        "u" => (5, 3),
        "y" => (5, 4),
        "enter" => (6, 0),
        "l" => (6, 1),
        "k" => (6, 2),
        "j" => (6, 3),
        "h" => (6, 4),
        "space" | " " => (7, 0),
        "symbol" | "symbol shift" | "sym shift" => (7, 1),
        "m" => (7, 2),
        "n" => (7, 3),
        "b" => (7, 4),
        _ => return None,
    };
    Some(pos)
}

/// A terminal key name (GOAL "Conventions"): one Spectrum key of the same
/// name ("p"), a '+'-joined chord pressing its keys in order — the modifier
/// first ("caps+7", "symbol+p", "caps+0" = DELETE) — or an arrow name, which
/// GOAL names as the CAPS SHIFT+5/6/7/8 chords (the BASIC manual's keyboard:
/// left 5, right 6, up 7, down 8).
fn key_positions(name: &str) -> Option<Vec<(u8, u8)>> {
    let n = name.to_ascii_lowercase();
    let parts: Vec<&str> = match n.as_str() {
        "left" => vec!["caps", "5"],
        "right" => vec!["caps", "6"],
        "up" => vec!["caps", "7"],
        "down" => vec!["caps", "8"],
        _ => n.split('+').collect(),
    };
    let mut pos = Vec::with_capacity(parts.len());
    for part in parts {
        pos.push(key_pos(part)?);
    }
    Some(pos)
}

/// Parse a keys.txt file: one `<frame> <key> <press|release>` event per
/// line, blank lines ignored; errors name the file, the line and the
/// problem (the CLI's one-line report). A chord key (GOAL's conventions)
/// expands to one event per key, modifier first.
pub fn parse_keys(path: &Path) -> Result<Vec<KeyEvent>, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("{}: cannot read: {e}", path.display()))?;
    let mut events = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let bad = |why: String| format!("{}: line {}: {why}", path.display(), i + 1);
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() != 3 {
            return Err(bad(format!(
                "expected '<frame> <key> <press|release>', got '{line}'"
            )));
        }
        let frame: u64 = fields[0]
            .parse()
            .map_err(|_| bad(format!("bad frame number '{}'", fields[0])))?;
        // F2 is the snapshot save (GOAL): a host key the machine acts on,
        // not a matrix key.
        let (host, positions) = if fields[1].eq_ignore_ascii_case("f2") {
            (Some(HostKey::Save), vec![(0u8, 0u8)])
        } else {
            (
                None,
                key_positions(fields[1])
                    .ok_or_else(|| bad(format!("unknown key '{}'", fields[1])))?,
            )
        };
        let pressed = match fields[2].to_ascii_lowercase().as_str() {
            "press" => true,
            "release" => false,
            other => return Err(bad(format!("expected 'press' or 'release', got '{other}'"))),
        };
        for (row, bit) in positions {
            events.push(KeyEvent {
                frame,
                row,
                bit,
                pressed,
                host,
            });
        }
    }
    Ok(events)
}

/// Headless run: boot `rom`, apply the scripted key events (frame-numbered)
/// before each frame, run `frames` frames, and write the final picture as a
/// 352x288 RGB PNG (stored-deflate; checks/png.py reads it back — never
/// this project's code). No terminal is touched; errors are strings for the
/// CLI's one-line report.
pub fn run_headless(
    rom: &[u8],
    frames: u64,
    screenshot: &Path,
    keys: Option<&Path>,
) -> Result<(), String> {
    let events = match keys {
        Some(p) => parse_keys(p)?,
        None => Vec::new(),
    };
    let mut machine = SpectrumMachine::new(rom);
    for frame in 1..=frames {
        apply_key_events(&mut machine, &events, frame, None);
        machine.frame();
    }
    let pixels = render_frame(&machine.bus, frames);
    png_rgb(screenshot, FRAME_W, FRAME_H, &pixels)
        .map_err(|e| format!("{}: cannot write: {e}", screenshot.display()))
}

/// M5a — a snapshot boot: the machine starts where it was saved. A `.sna`
/// (formats.htm: the 27-byte header — I; HL', DE', BC', AF'; HL, DE, BC, IY,
/// IX; the interrupt byte with bit 2 = IFF2 and bit 0 = EI/DI; R; AF, SP;
/// IntMode; BorderColor — then 49152 RAM bytes, the PC on the stack,
/// restarted with the RETN effect: pop PC, SP += 2) or a `.z80`
/// (z80format.htm: the 30-byte header with the PC at bytes 6-7; PC = 0 means
/// version 2/3, whose extra-header length — 23, or 54/55 — follows at byte
/// 30; then memory blocks of a 2-byte length — 0xFFFF = 16384 bytes
/// uncompressed — a page number and the data, pages 8/4/5 at 0x4000/0x8000/
/// 0xC000 on a 48K machine; the `ED ED xx yy` compression; the v1 data ends
/// `00 ED ED 00`).
pub fn load_snapshot(rom: &[u8], path: &Path) -> Result<SpectrumMachine, String> {
    let data = std::fs::read(path).map_err(|e| format!("{}: cannot read: {e}", path.display()))?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "sna" => load_sna(rom, path, &data),
        "z80" => load_z80(rom, path, &data),
        _ => Err(format!("{}: not a snapshot (.sna or .z80)", path.display())),
    }
}

/// The file is a snapshot boot (GOAL "How a person uses it": `game.z80`/
/// `game.sna` start the saved program at once) rather than a tape.
pub fn is_snapshot_path(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .as_deref(),
        Some("sna") | Some("z80")
    )
}

fn truncated(path: &Path, have: usize, need: usize) -> String {
    format!(
        "{}: truncated at offset {}: need {} more bytes",
        path.display(),
        have,
        need.saturating_sub(have)
    )
}

fn le16(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}

/// One decompressed byte into RAM at `base + out`, bounded by the page.
fn z80_put(
    bus: &mut SpectrumBus,
    base: u16,
    out: &mut usize,
    limit: usize,
    v: u8,
) -> Result<(), String> {
    if *out >= limit {
        return Err("compressed block overflows its page".into());
    }
    bus.write(base + *out as u16, v);
    *out += 1;
    Ok(())
}

/// The `ED ED xx yy` compression decoder (z80format.htm): a byte that is not
/// 0xED is literal; 0xED 0xED xx yy repeats yy xx times; 0xED followed by a
/// non-ED byte is that literal byte and the next one (the spec's `ED 6*00`
/// rule). Stops at `limit` bytes emitted, or at the v1 end marker.
fn z80_decompress(
    src: &[u8],
    bus: &mut SpectrumBus,
    base: u16,
    limit: usize,
    end: Option<&[u8]>,
) -> Result<(), String> {
    let mut off = 0usize;
    let mut out = 0usize;
    while out < limit {
        if let Some(m) = end {
            if src.len() - off < 4 {
                return Err("truncated compressed block".into());
            }
            if src[off..off + 4] == *m {
                return Ok(());
            }
        }
        if off >= src.len() {
            return Err("truncated compressed block".into());
        }
        let b = src[off];
        off += 1;
        if b == 0xED {
            if off >= src.len() {
                return Err("truncated compressed block".into());
            }
            let c = src[off];
            off += 1;
            if c == 0xED {
                if off + 2 > src.len() {
                    return Err("truncated compressed block".into());
                }
                let n = src[off] as usize;
                let v = src[off + 1];
                off += 2;
                for _ in 0..n {
                    z80_put(bus, base, &mut out, limit, v)?;
                }
            } else {
                z80_put(bus, base, &mut out, limit, b)?;
                z80_put(bus, base, &mut out, limit, c)?;
            }
        } else {
            z80_put(bus, base, &mut out, limit, b)?;
        }
    }
    Ok(())
}

fn load_sna(rom: &[u8], path: &Path, d: &[u8]) -> Result<SpectrumMachine, String> {
    if d.len() < 27 + 49152 {
        return Err(truncated(path, d.len(), 27 + 49152));
    }
    let h = &d[..27];
    let mut m = SpectrumMachine::new(rom);
    for (i, &b) in d[27..].iter().enumerate() {
        m.bus.write(0x4000 + i as u16, b);
    }
    // The PC is on the stack — the restart's pop reads it before the state
    // lands (the RETN effect: PC <- [SP], SP += 2).
    let sp = le16(h, 23);
    let pc = u16::from(m.bus.peek(sp)) | (u16::from(m.bus.peek(sp.wrapping_add(1))) << 8);
    m.cpu.set_state(&RegState {
        pc,
        sp: sp.wrapping_add(2),
        a: h[21],
        f: h[22],
        b: h[13],
        c: h[14],
        d: h[11],
        e: h[12],
        h: h[9],
        l: h[10],
        ix: le16(h, 17),
        iy: le16(h, 15),
    });
    m.cpu
        .set_shadow(le16(h, 7), le16(h, 5), le16(h, 3), le16(h, 1));
    m.cpu.set_i(h[0]);
    m.cpu.set_r_reg(h[20]);
    m.cpu.set_im(h[25]);
    m.cpu.set_iff2(h[19] & 4 != 0);
    m.cpu.set_int_on(h[19] & 1 != 0);
    m.bus.set_border(h[26]);
    Ok(m)
}

fn load_z80(rom: &[u8], path: &Path, d: &[u8]) -> Result<SpectrumMachine, String> {
    if d.len() < 30 {
        return Err(truncated(path, d.len(), 30));
    }
    let h = &d[..30];
    // Compatibility (z80format.htm): byte 12 of 255 is regarded as 1.
    let flags = if h[12] == 255 { 1 } else { h[12] };
    let mut m = SpectrumMachine::new(rom);
    m.cpu.set_state(&RegState {
        pc: le16(h, 6),
        sp: le16(h, 8),
        a: h[0],
        f: h[1],
        b: h[3],
        c: h[2],
        d: h[13],
        e: h[14],
        h: h[4],
        l: h[5],
        ix: le16(h, 25),
        iy: le16(h, 23),
    });
    m.cpu.set_shadow(
        (u16::from(h[21]) << 8) | u16::from(h[22]),
        le16(h, 15),
        le16(h, 17),
        le16(h, 19),
    );
    m.cpu.set_i(h[10]);
    m.cpu.set_r_reg(h[11] | ((flags & 1) << 7));
    m.cpu.set_im(h[29] & 3); // bits 0-1: interrupt mode (z80format.htm)
    m.cpu.set_iff2(h[28] != 0);
    m.cpu.set_int_on(h[27] != 0);
    m.bus.set_border((flags >> 1) & 7);
    let pc0 = le16(h, 6);
    if pc0 != 0 {
        // Version 1: the 48K follows the header — compressed (flags bit 5,
        // ended by 00 ED ED 00) or plain.
        if flags & 0x20 != 0 {
            z80_decompress(
                &d[30..],
                &mut m.bus,
                0x4000,
                49152,
                Some(&[0x00, 0xED, 0xED, 0x00]),
            )?;
        } else {
            if d.len() < 30 + 49152 {
                return Err(truncated(path, d.len(), 30 + 49152));
            }
            for (i, &b) in d[30..].iter().enumerate() {
                m.bus.write(0x4000 + i as u16, b);
            }
        }
        return Ok(m);
    }
    // Versions 2/3: the extra-header length at byte 30, the PC at 32-33,
    // then the memory blocks. GOAL's models are 48K: hardware modes 0/1.
    if d.len() < 35 {
        return Err(truncated(path, d.len(), 35));
    }
    let extra = le16(d, 30) as usize;
    let mode = d[34];
    if mode != 0 && mode != 1 {
        return Err(format!(
            "{}: not a 48K snapshot (hardware mode {mode})",
            path.display()
        ));
    }
    m.cpu.set_pc(le16(d, 32));
    let mut off = 32 + extra;
    while off < d.len() {
        if off + 3 > d.len() {
            return Err(truncated(path, off, off + 3));
        }
        let len = le16(d, off) as usize;
        let page = d[off + 2];
        off += 3;
        // 48K pages (z80format.htm): 8 -> 4000-7FFF, 4 -> 8000-BFFF,
        // 5 -> C000-FFFF; the others (ROMs, 128K banks) are not this
        // machine's — skipped.
        let base = match page {
            8 => 0x4000,
            4 => 0x8000,
            5 => 0xC000,
            _ => {
                off += if len == 0xFFFF { 16384 } else { len };
                continue;
            }
        };
        if len == 0xFFFF {
            if off + 16384 > d.len() {
                return Err(truncated(path, off, off + 16384));
            }
            for (i, &b) in d[off..off + 16384].iter().enumerate() {
                m.bus.write(base + i as u16, b);
            }
            off += 16384;
        } else {
            if off + len > d.len() {
                return Err(truncated(path, off, off + len));
            }
            z80_decompress(&d[off..off + len], &mut m.bus, base, 16384, None)?;
            off += len;
        }
    }
    Ok(m)
}

/// The headless snapshot run (the item's check): the snapshot starts the
/// machine, then exactly [`run_headless`]'s frame loop and picture.
pub fn run_headless_snapshot(
    rom: &[u8],
    frames: u64,
    screenshot: &Path,
    keys: Option<&Path>,
    file: &Path,
) -> Result<(), String> {
    let events = match keys {
        Some(p) => parse_keys(p)?,
        None => Vec::new(),
    };
    let mut machine = load_snapshot(rom, file)?;
    for frame in 1..=frames {
        apply_key_events(&mut machine, &events, frame, Some(file));
        machine.frame();
    }
    let pixels = render_frame(&machine.bus, frames);
    png_rgb(screenshot, FRAME_W, FRAME_H, &pixels)
        .map_err(|e| format!("{}: cannot write: {e}", screenshot.display()))
}

/// The path F2 saves to (GOAL "How a person uses it": next to the loaded
/// file, or in the current directory): the loaded file's stem with a `.z80`
/// extension, else `snapshot.z80` in the cwd.
pub fn snapshot_save_path(loaded: Option<&Path>) -> std::path::PathBuf {
    loaded
        .map(|p| p.with_extension("z80"))
        .unwrap_or_else(|| std::path::PathBuf::from("snapshot.z80"))
}

/// The v1 compressor (z80format.htm): runs of at least five equal bytes are
/// coded `ED ED xx yy` ("byte yy repeated xx times"); ED runs of two or more
/// are coded `ED ED 02 ED`; a literal ED directly before a coded run keeps
/// one byte of the run literal (the spec's `ED 6*00` -> `ED 00 ED ED 05 00`),
/// because the decoder reads `ED ED` as the code prefix.
fn z80_compress(data: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut i = 0;
    let mut prev_ed = false;
    while i < data.len() {
        let mut n = 1;
        while i + n < data.len() && data[i + n] == data[i] {
            n += 1;
        }
        let v = data[i];
        if v == 0xED && n >= 2 {
            let mut left = n;
            while left > 0 {
                let c = left.min(255) as u8;
                out.extend_from_slice(&[0xED, 0xED, c, 0xED]);
                left -= c as usize;
            }
            i += n;
            prev_ed = true;
            continue;
        }
        if n >= 5 && !(prev_ed && n < 6) {
            let mut left = if prev_ed { n - 1 } else { n };
            if prev_ed {
                out.push(v); // break the ED-ED adjacency
            }
            while left >= 5 {
                let c = left.min(255) as u8;
                out.extend_from_slice(&[0xED, 0xED, c, v]);
                left -= c as usize;
            }
            for _ in 0..left {
                out.push(v);
            }
            i += n;
            prev_ed = false;
            continue;
        }
        out.push(v);
        prev_ed = v == 0xED;
        i += 1;
    }
    out
}

/// Save the running machine as a .z80 version 1 snapshot (GOAL "How a person
/// uses it": F2 writes it and shows its name; z80format.htm's header — A, F,
/// BC, HL, PC at 6-7, SP, I, R with bit 7 in the flags' bit 0, flags with
/// the border in bits 1-3 and the compressed bit 5, DE, BC', DE', HL', A',
/// F', IY, IX, IFF1, IFF2, IM — then the 48K compressed and ended
/// `00 ED ED 00`). Errors are strings for the CLI's one-line report.
pub fn save_z80_v1(machine: &SpectrumMachine, path: &Path) -> Result<(), String> {
    let st = machine.cpu.get_state();
    let (af2, bc2, de2, hl2) = machine.cpu.shadow_regs();
    let r = machine.cpu.r();
    let mut h = [0u8; 30];
    h[0] = st.a;
    h[1] = st.f;
    h[2] = st.c; // BC, LSB (C) first
    h[3] = st.b;
    h[4] = st.h;
    h[5] = st.l;
    h[6] = st.pc as u8;
    h[7] = (st.pc >> 8) as u8;
    h[8] = st.sp as u8;
    h[9] = (st.sp >> 8) as u8;
    h[10] = machine.cpu.i();
    h[11] = r & 0x7f; // R's bit 7 is not significant here
    h[12] = (r >> 7) | ((machine.bus.border() & 7) << 1) | 0x20; // bit 0 = R7, bits 1-3 border, bit 5 compressed
    h[13] = st.d;
    h[14] = st.e;
    h[15] = bc2 as u8;
    h[16] = (bc2 >> 8) as u8;
    h[17] = de2 as u8;
    h[18] = (de2 >> 8) as u8;
    h[19] = hl2 as u8;
    h[20] = (hl2 >> 8) as u8;
    h[21] = (af2 >> 8) as u8; // A'
    h[22] = af2 as u8; // F'
    h[23] = st.iy as u8;
    h[24] = (st.iy >> 8) as u8;
    h[25] = st.ix as u8;
    h[26] = (st.ix >> 8) as u8;
    h[27] = u8::from(machine.cpu.int_enabled()); // 0 = DI, otherwise EI
    h[28] = u8::from(machine.cpu.iff2());
    h[29] = machine.cpu.im() & 3; // bits 0-1: interrupt mode
    let mut ram = vec![0u8; 49152];
    for (i, b) in ram.iter_mut().enumerate() {
        *b = machine.bus.peek(0x4000 + i as u16);
    }
    let mut out = Vec::with_capacity(30 + 49152 + 4);
    out.extend_from_slice(&h);
    out.extend_from_slice(&z80_compress(&ram));
    out.extend_from_slice(&[0x00, 0xED, 0xED, 0x00]);
    std::fs::write(path, &out).map_err(|e| format!("{}: cannot write: {e}", path.display()))
}

/// One frame's key events: matrix keys to the keyboard, the F2 host key to
/// the snapshot save (GOAL: F2 writes the .z80 next to the loaded file and
/// shows its name on one line; a failed save reports one line and the run
/// goes on).
fn apply_key_events(
    machine: &mut SpectrumMachine,
    events: &[KeyEvent],
    frame: u64,
    loaded: Option<&Path>,
) {
    for ev in events.iter().filter(|e| e.frame == frame) {
        if ev.host == Some(HostKey::Save) {
            if ev.pressed {
                let path = snapshot_save_path(loaded);
                match save_z80_v1(machine, &path) {
                    Ok(()) => println!("{}", path.display()),
                    Err(e) => println!("{e}"),
                }
            }
            continue;
        }
        machine.bus.set_key(ev.row, ev.bit, ev.pressed);
    }
}

/// M3a-2 autostart/feed tuning, swept against the real loader (NOTES's M3a-2
/// handoff: the loader's sync starts (956, 3493] T after its confirm edge +
/// 256×4336; the leader is the ROM's 256 counted edge pairs). See
/// [`run_headless_tape_tuned`].
#[derive(Debug, Clone, Copy)]
pub struct TapeTuning {
    /// Frame `LOAD ""` ENTER is typed.
    pub load_frame: u64,
    /// Frame the tape's first leader edge is anchored at — the ROM's LD_START
    /// (so the loader phase-locks onto edge 0; ~11 frames after the keys).
    pub feed_start_frame: u64,
    /// Leader edges of the FIRST block of a pair (the ROM's 256 counted pairs
    /// + the LD_WAIT leader it burns before confirming).
    pub leader_edges: u64,
    /// Quiet gap from the last leader edge to the sync (the LD_SYNC window is
    /// ≈(956, 2214] T: the edge must land ≥ $D4 passes after the confirm and
    /// the sync's second edge must still be found before B wraps).
    pub sync_gap: u64,
    /// Leader edges of the SECOND block of a pair: its LD_BYTES re-enters with
    /// the previous block's decode leftover in B, so its LD_WAIT burns a
    /// different number of edges (swept).
    pub leader_edges2: u64,
    /// Sync gap of the second block (same window as the first's).
    pub sync_gap2: u64,
    /// Idle-high T-states held after each block's last bit, before the next
    /// block's first leader edge: the ROM re-reads EAR at each block's LD_BYTES
    /// entry (0562), and the hold gives it a clean idle-high to lock onto, so
    /// every block's LD_START sees the same first-edge timing (swept).
    pub block_hold: u64,
    /// Frames after the first block pair's tape runs out before `RUN` ENTER.
    pub run_margin: u64,
    /// Frames after `RUN` before the second block pair's feed is anchored
    /// (the program's `LOAD "" CODE` LD_START).
    pub feed2_lead: u64,
}

impl Default for TapeTuning {
    fn default() -> Self {
        TapeTuning {
            load_frame: 200,
            // The 10-frame key cadence puts `LOAD ""` ENTER at load_frame+80;
            // LD_START locks ~25 frames later (measured: cyan at 301–305).
            feed_start_frame: 305,
            leader_edges: 1513,
            // LD_SYNC (058F) retries while B ≥ $D4 and accepts the first edge
            // with B < $D4 — the sync's first edge must land <≈938T (358+10×58)
            // after the count end, so the count's last edge is the retry anchor
            // and 059B then consumes the sync's finishing edge (the first bit's
            // off-start): every bit measures its OWN two pulses (0→194, 1→224,
            // clean around $CB). At 1400/1700 the first edge was ≥$D4 away →
            // retry locked the finishing edge → one-edge alignment shift →
            // adjacent-pair 01/10 sums sat on the $CB threshold (FA-vs-00).
            // Measured: tests/sp_tape_decode.rs.
            sync_gap: 700,
            // blk1's count end (256 pairs × 4336 T after its LD_WAIT+confirm)
            // lands 2728 T before its sync edge at L2=1532: LD_SYNC retries
            // once (B ≥ $D4) and the retry accepts the edge at 535 T (B <
            // $D4) — measured: tests/sp_tape_decode.rs (count end 28236844,
            // sync 28237379). The old 1514/1515 guesses came from the
            // reversed-window misdiagnosis (one-edge alignment shift).
            leader_edges2: 1532,
            // Same close-edge window as the first block's (LD_SYNC accepts
            // B < $D4, <≈938T after the count end).
            sync_gap2: 700,
            block_hold: 700,
            run_margin: 20,
            feed2_lead: 5,
        }
    }
}

/// The autostart key events: `LOAD ""` ENTER at `load_frame` (the first key
/// enters the editor in K mode, 'j' is the LOAD keyword, `"` is SYMBOL SHIFT +
/// P, ENTER ends the line), then `RUN` ENTER at `run_frame` (the program's
/// first line does the `LOAD "" CODE` and runs the code block). The cadence is
/// the proven one (sp02's keys file, GOAL "Conventions"): every press and
/// release 10 frames apart, the modifier pressed before and released after the
/// key it modifies, so the ROM's keyboard scan reads each chord cleanly.
pub fn autostart_events(load_frame: u64, run_frame: u64) -> Vec<KeyEvent> {
    const STEP: u64 = 10;
    // (row, bit) of each key: j = LOAD, symbol shift, p, enter, r = RUN.
    let j = (6u8, 3u8);
    let sym = (7u8, 1u8);
    let p = (5u8, 0u8);
    let enter = (6u8, 0u8);
    let r = (2u8, 3u8);
    let mut ev = Vec::new();
    let mut x = load_frame;
    let key = |ev: &mut Vec<KeyEvent>, x: &mut u64, k: (u8, u8), pressed: bool| {
        ev.push(KeyEvent {
            frame: *x,
            row: k.0,
            bit: k.1,
            pressed,
            host: None,
        });
        *x += STEP;
    };
    // LOAD "" ENTER: j, then two SYMBOL SHIFT+P quotes, then ENTER.
    key(&mut ev, &mut x, j, true);
    key(&mut ev, &mut x, j, false);
    for _ in 0..2 {
        key(&mut ev, &mut x, sym, true);
        key(&mut ev, &mut x, p, true);
        key(&mut ev, &mut x, p, false);
        key(&mut ev, &mut x, sym, false);
    }
    key(&mut ev, &mut x, enter, true);
    key(&mut ev, &mut x, enter, false);
    // RUN ENTER at run_frame.
    let mut y = run_frame;
    key(&mut ev, &mut y, r, true);
    key(&mut ev, &mut y, r, false);
    key(&mut ev, &mut y, enter, true);
    key(&mut ev, &mut y, enter, false);
    ev
}

/// Headless tape run (M3a-2): boot `rom`, type `LOAD ""` ENTER at boot so the
/// ROM's own loader reads the tape fed through EAR, type `RUN` once the first
/// block pair (the BASIC program) is in, and let the program's `LOAD "" CODE`
/// read the code block — so `i8080 spectrum z80doc.tap` runs the test. The
/// tape is fed as the ROM's SAVE-shaped waveform (see [`TapeFeed`]); each block
/// pair is its own feed anchored so the loader phase-locks onto its first
/// leader edge. Writes the final picture as a 352x288 RGB PNG.
pub fn run_headless_tape(
    rom: &[u8],
    frames: u64,
    screenshot: &Path,
    tape: &Path,
    keys: Option<&Path>,
) -> Result<(), String> {
    run_headless_tape_tuned(rom, frames, screenshot, tape, &TapeTuning::default(), keys)
}

/// [`run_headless_tape`] with explicit tuning (the sweep hooks) and the
/// scripted key events (M4b: the game's own keys, frame-numbered, applied
/// before each frame like [`run_headless`]'s).
pub fn run_headless_tape_tuned(
    rom: &[u8],
    frames: u64,
    screenshot: &Path,
    tape: &Path,
    tune: &TapeTuning,
    keys: Option<&Path>,
) -> Result<(), String> {
    let machine = run_tape_machine(rom, frames, tape, tune, keys)?;
    let pixels = render_frame(&machine.bus, frames);
    png_rgb(screenshot, FRAME_W, FRAME_H, &pixels)
        .map_err(|e| format!("{}: cannot write: {e}", screenshot.display()))
}

/// The per-block specs both feeds share: the first block of a pair locks with
/// `(leader_edges, sync_gap)`, the second with `(leader_edges2, sync_gap2)`
/// (its LD_WAIT burns a different number of edges — see [`TapeTuning`]).
fn tape_specs(tune: &TapeTuning) -> [BlockSpec; 2] {
    [
        BlockSpec {
            leader_edges: tune.leader_edges,
            sync_gap: tune.sync_gap,
        },
        BlockSpec {
            leader_edges: tune.leader_edges2,
            sync_gap: tune.sync_gap2,
        },
    ]
}

/// The tape's second and later block pairs: each pair waits idle-high until
/// the ROM's loader is entered — the LD_WAIT loop head at 056B/056C, the same
/// entry every `LOAD` takes — then the pair's leader starts at that moment. A
/// static anchor cannot work: the program's `LOAD "" CODE` and the code
/// loader's own LOADs come long after RUN, at data-dependent moments (the
/// Castaway run's program LOAD is ~36 frames after RUN, its code loader's
/// LOADs much later still).
struct PairFeed {
    /// The tape's blocks past the first pair, in pairs of two.
    pairs: Vec<Vec<u8>>,
    next: usize,
    specs: [BlockSpec; 2],
    hold: u64,
    armed: bool,
    /// Machine T-state at which the active segment's timeline ends; u64::MAX
    /// when idle.
    active_end: u64,
}

impl PairFeed {
    fn new(rest: &[u8], specs: [BlockSpec; 2], hold: u64) -> Result<PairFeed, String> {
        let mut pairs: Vec<Vec<u8>> = Vec::new();
        let mut off = 0usize;
        while off < rest.len() {
            let (pair, tail) =
                crate::tape_feed::split_tap(&rest[off..], 2).map_err(|e| e.to_string())?;
            pairs.push(pair);
            off = rest.len() - tail.len();
        }
        Ok(PairFeed {
            pairs,
            next: 0,
            specs,
            hold,
            armed: false,
            active_end: u64::MAX,
        })
    }

    /// One step of the machine: retire an ended segment, and on the first
    /// loader entry after arming start the next pair's leader at the entry.
    fn tick(&mut self, machine: &mut SpectrumMachine, t: u64, pc: u16) {
        if self.active_end != u64::MAX {
            if t < self.active_end {
                return; // the active segment is still on the wire
            }
            self.active_end = u64::MAX;
        }
        if !self.armed || self.next >= self.pairs.len() {
            return;
        }
        if matches!(pc, 0x056B | 0x056C) {
            if let Ok(feed) =
                TapeFeed::new_blocks(&self.pairs[self.next], t, &self.specs, self.hold)
            {
                self.active_end = t + feed.end_time();
                self.next += 1;
                machine.set_ear_feed(feed);
            }
        }
    }

    /// True once every pair has been handed to the wire (the last feed may
    /// still be transmitting): the program has taken all the tape it asked
    /// for. The tty session races the machine at host speed until then (the
    /// loading picture is prompt) and paces real time after — the game is up
    /// and its input window is a machine-time window (Castaway answers SPACE
    /// up to ~f8000, not at f10000+), so pacing from here keeps the machine
    /// inside the window for the ~170 s of real time a person takes to type.
    /// (Pacing only at true exhaustion — the last feed's end — would leave
    /// ~20 s: Castaway's main block transmits for 7600 frames.)
    fn done(&self) -> bool {
        self.armed && self.next >= self.pairs.len()
    }
}

/// Run the tape pipeline (boot, `LOAD ""`, `RUN`, the code block) and return
/// the machine, for the detector and the picture writer alike.
fn run_tape_machine(
    rom: &[u8],
    frames: u64,
    tape: &Path,
    tune: &TapeTuning,
    keys: Option<&Path>,
) -> Result<SpectrumMachine, String> {
    run_tape_machine_hooked(rom, frames, tape, tune, keys, None)
}

/// The tuned tape pipeline's machine after `frames` frames — the state the
/// headless screenshot is drawn from, kept in hand for the tests that compare
/// the renderers against the bitmap (the CLI's own path writes the file and
/// drops the machine).
pub fn run_tape_to_machine(
    rom: &[u8],
    frames: u64,
    tape: &Path,
) -> Result<SpectrumMachine, String> {
    run_tape_machine(rom, frames, tape, &TapeTuning::default(), None)
}

/// The observation hook `run_tape_machine_hooked` takes: called per 4T chunk
/// with the machine and the chunk-end T-state; `None` is the product path.
pub type TapeHook<'a> = Option<&'a mut (dyn FnMut(&mut SpectrumMachine, u64) + 'a)>;

/// [`run_tape_machine`] with a per-4T-chunk observation hook (the machine and
/// the chunk-end T-state) — the scoped cause-trace means for the Castaway
/// loader-death window (wiki/Castaway Loader Death.md); `None` is the product
/// path.
pub fn run_tape_machine_hooked(
    rom: &[u8],
    frames: u64,
    tape: &Path,
    tune: &TapeTuning,
    keys: Option<&Path>,
    mut hook: TapeHook<'_>,
) -> Result<SpectrumMachine, String> {
    let tap = std::fs::read(tape).map_err(|e| format!("{}: cannot read: {e}", tape.display()))?;
    let (first_pair, rest) =
        crate::tape_feed::split_tap(&tap, 2).map_err(|e| format!("{}: {e}", tape.display()))?;
    let specs = tape_specs(tune);
    let mut pairs = PairFeed::new(&rest, specs, tune.block_hold)?;
    let mut machine = SpectrumMachine::new(rom);
    let start1 = tune.feed_start_frame * SP_FRAME_TSTATES;
    let feed1 = TapeFeed::new_blocks(&first_pair, start1, &specs, tune.block_hold)
        .map_err(|e| format!("{}: {e}", tape.display()))?;
    let feed1_end = start1 + feed1.end_time();
    machine.set_ear_feed(feed1);
    let run_frame = feed1_end / SP_FRAME_TSTATES + tune.run_margin;
    let mut events = autostart_events(tune.load_frame, run_frame);
    // M4b: the scripted keys file's events join the autostart's, frame-numbered
    // and applied before each frame like run_headless's.
    if let Some(p) = keys {
        events.extend(parse_keys(p)?);
    }
    for frame in 1..=frames {
        apply_key_events(&mut machine, &events, frame, Some(tape));
        if frame == run_frame {
            pairs.armed = true;
            // M3a-2c-r2e: from the autostart's RUN frame the bus holds the
            // ROM's frame-sync counter (SCR-CT 0x5C8C) off its `scroll?`
            // trigger — the frame-accurate IRQ model never lets the ROM's
            // own bottom-hit reload happen (NOTES 2026-12-18 11:55).
            machine.bus.set_scr_hold(true);
        }
        let frame_start = machine.cpu.cycles();
        while machine.cpu.cycles().wrapping_sub(frame_start) < SP_FRAME_TSTATES {
            machine.run_budget(4);
            let t = machine.cpu.cycles();
            let pc = machine.cpu.pc();
            pairs.tick(&mut machine, t, pc);
            if let Some(h) = hook.as_deref_mut() {
                h(&mut machine, t);
            }
        }
    }
    Ok(machine)
}

/// The sweep hook: run the pipeline and report whether the code block landed
/// at 32768 (the loader decoded both block pairs and the program's `LOAD ""
/// CODE` wrote the code there).
pub fn tape_code_loaded(
    rom: &[u8],
    frames: u64,
    tape: &Path,
    tune: &TapeTuning,
) -> Result<bool, String> {
    let machine = run_tape_machine(rom, frames, tape, tune, None)?;
    let first = machine.bus.peek(32768);
    Ok(first != 0)
}

/// The screen as 24 rows of text — each cell's eight glyph rows matched
/// against the ROM's own charset (the same ground truth checks/text.py reads
/// screenshots with), for detectors that read the ROM's reports.
pub fn screen_text(bus: &SpectrumBus, rom: &[u8]) -> Vec<String> {
    (0..24u16)
        .map(|cy| {
            (0..32u16)
                .map(|cx| cell_code(bus, rom, cx, cy) as char)
                .collect::<String>()
        })
        .collect()
}

/// The sweep hook for the first block pair only: boot, type `LOAD ""` ENTER,
/// feed the first pair, and report whether the loader decoded it (the ROM's
/// `0 OK` report on screen). This isolates the feed1 tuning (anchor, leader
/// edges, sync gap) from the second pair's `RUN`/feed2 phase.
pub fn tape_first_load_ok(
    rom: &[u8],
    frames: u64,
    tape: &Path,
    tune: &TapeTuning,
) -> Result<bool, String> {
    let tap = std::fs::read(tape).map_err(|e| format!("{}: cannot read: {e}", tape.display()))?;
    let (first_pair, _rest) =
        crate::tape_feed::split_tap(&tap, 2).map_err(|e| format!("{}: {e}", tape.display()))?;
    let mut machine = SpectrumMachine::new(rom);
    let start1 = tune.feed_start_frame * SP_FRAME_TSTATES;
    let feed1 = TapeFeed::new_blocks(&first_pair, start1, &tape_specs(tune), tune.block_hold)
        .map_err(|e| format!("{}: {e}", tape.display()))?;
    machine.set_ear_feed(feed1);
    let events = autostart_events(tune.load_frame, frames.saturating_add(1000)); // no RUN
    for frame in 1..=frames {
        for ev in events.iter().filter(|e| e.frame == frame) {
            machine.bus.set_key(ev.row, ev.bit, ev.pressed);
        }
        machine.frame();
    }
    Ok(screen_text(&machine.bus, rom)
        .iter()
        .any(|row| row.contains("0 OK")))
}

/// Write `rgb` (w*h*3 bytes) as a non-interlaced 8-bit RGB PNG: IHDR +
/// IDAT + IEND, filter 0 per row, the zlib stream of stored (uncompressed)
/// deflate blocks — the same hand-rolled writer the grayscale screenshots
/// use (the dependency policy allows no compression crate).
fn png_rgb(path: &Path, w: u32, h: u32, rgb: &[u8]) -> std::io::Result<()> {
    std::fs::write(path, crate::png_rgb(w, h, rgb))
}

/// Ctrl-] — the emulator's quit key from anywhere (GOAL): crossterm 0.29
/// reports the byte 0x1D as Char('5') with the control modifier, the literal
/// Char(']') form is accepted too (main.rs's boot_tty rule).
fn is_quit_key(k: &crossterm::event::KeyEvent) -> bool {
    k.modifiers
        .contains(crossterm::event::KeyModifiers::CONTROL)
        && matches!(
            k.code,
            crossterm::event::KeyCode::Char(']') | crossterm::event::KeyCode::Char('5')
        )
}

/// The tty session's real-time pace: the Spectrum runs 50.08 frames a second
/// (GOAL "Facts about the target": 69888 T-states a frame at 3.5 MHz), so
/// the session runs one frame per 19.968 ms of wall clock. An unpaced session
/// runs the screen at thousands of frames a second — the copyright window
/// (frames 0-120) races past in milliseconds, the flashing K cursor blurs,
/// and no terminal can watch the machine. Drift-free: each wait sleeps to
/// the next frame's deadline, resyncing (never fast-forwarding) when the
/// host falls behind.
pub struct FramePacer {
    next: std::time::Instant,
}

/// One frame at the real machine's rate: 69888 T-states / 3.5 MHz = 19.968 ms
/// = 19968 µs.
pub const TTY_FRAME_NS: u64 = 19_968 * 1_000;

impl FramePacer {
    /// A pacer due now (the session's first frame starts at once).
    pub fn new() -> FramePacer {
        FramePacer {
            next: std::time::Instant::now(),
        }
    }

    /// Sleep to the next frame's deadline (one frame per [`TTY_FRAME_NS`]).
    pub fn wait(&mut self) {
        self.next += std::time::Duration::from_nanos(TTY_FRAME_NS);
        let now = std::time::Instant::now();
        if self.next > now {
            std::thread::sleep(self.next - now);
        } else {
            // Hopelessly behind (a stalled host): resync to now, never
            // fast-forward the deadline into a burst.
            self.next = now;
        }
    }
}

impl Default for FramePacer {
    fn default() -> Self {
        FramePacer::new()
    }
}

/// The interactive session (M2, GOAL "How a person uses it"): raw mode; the
/// 24x32 screen drawn as coloured text — each cell its own charset character
/// in its attribute's ink on paper (bright picks the brighter palette, a
/// flashing cell swaps ink and paper every 16 frames), changed cells only;
/// typed keys through the terminal→Spectrum map, a typed key held just long
/// enough to register once and a held key (the terminal's auto-repeat) kept
/// down; Ctrl-] quits and leaves the terminal exactly as it was.
pub fn run_tty(rom: &[u8], graphics: bool) -> Result<(), String> {
    run_tty_taped(rom, None, graphics)
}

/// The interactive session with a tape (GOAL "How a person uses it":
/// `i8080 spectrum game.tap` switches on and loads the tape at once): the
/// same session as [`run_tty`], with the tape fed through EAR exactly the
/// way [`run_tape_machine_hooked`] feeds it headless — the first block pair
/// anchored at the tuning's feed frame, the boot `LOAD ""` autostart typed by
/// the machine's own keys, `RUN` at the first pair's end, and the later
/// pairs' [`PairFeed`] armed from there.
pub fn run_tty_tape(rom: &[u8], tape: &Path, graphics: bool) -> Result<(), String> {
    run_tty_taped(rom, Some(tape), graphics)
}

fn run_tty_taped(rom: &[u8], tape: Option<&Path>, graphics: bool) -> Result<(), String> {
    let mut out = std::io::stdout();
    if crossterm::terminal::enable_raw_mode().is_err() {
        return Err("cannot initialize the terminal".into());
    }
    let res = run_tty_inner(rom, tape, graphics, &mut out);
    let _ = crossterm::execute!(out, crossterm::cursor::Show);
    let _ = crossterm::terminal::disable_raw_mode();
    res
}

/// The session loop: one frame per step — pace the machine, expire the holds,
/// read the keys, redraw the changed cells; Ctrl-] ends it Ok. With a tape,
/// the autostart keys and the tape feed run as in [`run_tape_machine_hooked`].
fn run_tty_inner(
    rom: &[u8],
    tape: Option<&Path>,
    graphics: bool,
    out: &mut std::io::Stdout,
) -> Result<(), String> {
    use crossterm::event::{Event, KeyCode, KeyEventKind};
    // A `.sna`/`.z80` is the snapshot boot (M5a): the machine starts where
    // it was saved, no tape feed; any other file is the tape.
    let mut machine = match tape {
        Some(p) if is_snapshot_path(p) => load_snapshot(rom, p)?,
        _ => SpectrumMachine::new(rom),
    };
    // The tape state, when a tape was given: the first pair's feed anchored
    // at the tuning's feed frame, the later pairs' feed armed at the RUN
    // frame, and the autostart's `LOAD ""`/`RUN` key events.
    let mut pairs: Option<PairFeed> = None;
    let mut events: Vec<KeyEvent> = Vec::new();
    let mut run_frame = u64::MAX;
    if let Some(tape) = tape {
        if !is_snapshot_path(tape) {
            let tune = TapeTuning::default();
            let tap =
                std::fs::read(tape).map_err(|e| format!("{}: cannot read: {e}", tape.display()))?;
            let (first_pair, rest) = crate::tape_feed::split_tap(&tap, 2)
                .map_err(|e| format!("{}: {e}", tape.display()))?;
            let specs = tape_specs(&tune);
            pairs = Some(PairFeed::new(&rest, specs, tune.block_hold)?);
            let start1 = tune.feed_start_frame * SP_FRAME_TSTATES;
            let feed1 = TapeFeed::new_blocks(&first_pair, start1, &specs, tune.block_hold)
                .map_err(|e| format!("{}: {e}", tape.display()))?;
            let feed1_end = start1 + feed1.end_time();
            machine.set_ear_feed(feed1);
            run_frame = feed1_end / SP_FRAME_TSTATES + tune.run_margin;
            events = autostart_events(tune.load_frame, run_frame);
        }
    }
    if out
        .write_all(b"\x1b[2J\x1b[H")
        .and_then(|()| out.flush())
        .is_err()
    {
        return Err("terminal write error".into());
    }
    let mut frame = 0u64;
    // The pace: one frame per 19.968 ms of wall clock (FramePacer) — the
    // machine runs at its own rate, the screen is watchable and the game
    // answerable to keys. A tape run races at the host's speed WHILE THE TAPE
    // IS BEING FED: GOAL's non-goals exclude "loading at real tape speed",
    // and the tape decodes at the ROM's pulse rate in machine T-states, so at
    // the real-time pace a game's loading screen only appears after the tape's
    // full real-time length (Castaway's art ~frame 1400 = 28 s — a person
    // stares at a dead blank screen that long). Racing the feed lands the
    // picture within a second. The race ends when every tape pair has been
    // handed to the wire (PairFeed::done — Castaway: the last pair starts at
    // ~f1335, just before the game is up): from there the session paces real
    // time, because a game's input window is a machine-time window (QA
    // 2026-12-19: racing the whole way left the machine hours of machine time
    // ahead by the time a person typed — Castaway answers SPACE up to ~f8000
    // and not at f10000+, headless keys files — the game was dead to input).
    // Pacing from the last pair's start keeps the machine inside the window
    // for the ~170 s of real time a person takes to type; pacing only at the
    // last feed's END would leave ~20 s (Castaway's main block transmits for
    // 7600 frames). The snapshot boot (no tape feed) stays real-time paced
    // throughout.
    let mut paced = pairs.is_none();
    let mut pacer = FramePacer::new();
    // Typed keys go through a single lane: one chord held at a time — the ROM
    // scans one key per pass, so a burst of simultaneous presses loses keys
    // (a whole typed line in one write typed nothing). A chord taken off the
    // queue is held one frame (M2a's repair: the ROM sees a key once); the
    // terminal's auto-repeat of the lane's chord pushes its release out, so a
    // held key stays held (GOAL Conventions); anything else queues.
    let mut lane: Option<(Vec<(u8, u8)>, u64)> = None;
    let mut queue: std::collections::VecDeque<Vec<(u8, u8)>> = std::collections::VecDeque::new();
    let mut shown = vec![u32::MAX; BLOCK_COLS * BLOCK_ROWS];
    let mut last_release = 0u64;
    // The K-mode state the tty presents to the ROM: K mode is on from the
    // first key (the editor starts in K mode), clears when a keyword is
    // sent, and is back on after ENTER. Typed letters buffer into a word
    // that flushes on the next non-letter or after IDLE_FRAMES of quiet, so
    // a keyword typed as a word reaches the ROM as the ROM's own key
    // sequence for it (the keyword's key, the word swallowed) — `PRINT`
    // typed letter by letter in K mode enters the PRINT keyword with no
    // `RINT` garbage, and a space outside a keyword word types as SPACE.
    let mut entered = false;
    let mut k_mode = false;
    let mut word: Vec<char> = Vec::new();
    let mut last_char = 0u64;
    loop {
        frame += 1;
        // The autostart's keys and the pair feed arm exactly as the headless
        // tape run applies them (run_tape_machine_hooked): events on their
        // frame, the pair feed armed and the SCR-CT held off from RUN.
        apply_key_events(&mut machine, &events, frame, tape);
        if frame == run_frame {
            if let Some(p) = pairs.as_mut() {
                p.armed = true;
            }
            machine.bus.set_scr_hold(true);
        }
        if pairs.is_some() {
            let frame_start = machine.cpu.cycles();
            while machine.cpu.cycles().wrapping_sub(frame_start) < SP_FRAME_TSTATES {
                machine.run_budget(4);
                if let Some(p) = pairs.as_mut() {
                    let t = machine.cpu.cycles();
                    let pc = machine.cpu.pc();
                    p.tick(&mut machine, t, pc);
                }
            }
        } else {
            machine.frame();
        }
        let mut released_now = false;
        if lane.as_ref().is_some_and(|(_, until)| frame >= *until) {
            if let Some((chord, _)) = lane.take() {
                for &(row, bit) in &chord {
                    machine.bus.set_key(row, bit, false);
                }
                last_release = frame;
                released_now = true;
            }
        }
        // The sp02 spacing: a frame of all-up between keys at least, and the
        // next chord no sooner than GAP_FRAMES after the last release — the
        // headless keys file's proven cadence (press f, release f+10, next
        // press f+20); shorter cycles garble the ROM's key edges.
        if lane.is_none() && !released_now && frame >= last_release + GAP_FRAMES {
            if let Some(chord) = queue.pop_front() {
                for &(row, bit) in &chord {
                    machine.bus.set_key(row, bit, true);
                }
                // The whole chord stays held HOLD_FRAMES: a CAPS/SYMBOL chord
                // is only a chord while its modifier is down (M2a's symbol+p
                // held the shift 30 frames); one frame of it garbles the scan.
                lane = Some((chord, frame + HOLD_FRAMES));
            }
        }
        // The idle flush: a word the typist paused on is sent as itself.
        if !word.is_empty() && frame >= last_char + IDLE_FRAMES {
            flush_word(&mut word, &mut queue, &mut entered, &mut k_mode);
        }
        while crossterm::event::poll(std::time::Duration::ZERO).unwrap_or(false) {
            let Ok(Event::Key(k)) = crossterm::event::read() else {
                continue;
            };
            if is_quit_key(&k) {
                return Ok(());
            }
            // F2 (GOAL "How a person uses it"): save the running machine,
            // its name on one line — the same act as the headless runs'
            // F2 host key.
            if matches!(k.code, KeyCode::F(2)) {
                if !matches!(k.kind, KeyEventKind::Release) {
                    let path = snapshot_save_path(tape);
                    match save_z80_v1(&machine, &path) {
                        Ok(()) => println!("{}", path.display()),
                        Err(e) => println!("{e}"),
                    }
                }
                continue;
            }
            // A letter buffers into the word (it flushes on the next
            // non-letter or on idle); its release is a no-op while it buffers
            // (the lane holds what was sent), and a repeat of the word's last
            // letter neither balloons the word nor re-types a held key.
            if let KeyCode::Char(c) = k.code {
                if c.is_ascii_alphabetic()
                    && !k
                        .modifiers
                        .contains(crossterm::event::KeyModifiers::CONTROL)
                {
                    match k.kind {
                        KeyEventKind::Release => continue,
                        KeyEventKind::Repeat => {
                            if word.last() == Some(&c) {
                                continue;
                            }
                            let chords = typed_chords(c).unwrap_or_default();
                            if lane.as_ref().is_some_and(|(chord, _)| *chord == chords) {
                                lane = Some((chords, frame + HOLD_FRAMES));
                            }
                            continue;
                        }
                        _ => {
                            word.push(c);
                            last_char = frame;
                            continue;
                        }
                    }
                }
            }
            // A non-letter: flush the buffered word first, then this key.
            flush_word(&mut word, &mut queue, &mut entered, &mut k_mode);
            let ctrl = k
                .modifiers
                .contains(crossterm::event::KeyModifiers::CONTROL);
            let chords: Vec<(u8, u8)> = match k.code {
                // The terminal's Enter byte 0x0a (play's Go-quoted `\n`):
                // crossterm in raw mode parses it as Ctrl+J, not Enter —
                // it is ENTER, the key that stores the line.
                KeyCode::Char('j') if ctrl => vec![(6, 0)],
                KeyCode::Char(_) if ctrl => continue,
                KeyCode::Char(c) => match typed_chords(c) {
                    Some(chords) => chords,
                    None => continue,
                },
                KeyCode::Enter => vec![(6, 0)],
                // GOAL's conventions through the key map: backspace is
                // DELETE (CAPS SHIFT+0), the arrows the CAPS SHIFT+5/6/7/8
                // chords (left 5, right 6, up 7, down 8).
                KeyCode::Backspace => key_positions("caps+0").unwrap_or_default(),
                KeyCode::Left => key_positions("left").unwrap_or_default(),
                KeyCode::Right => key_positions("right").unwrap_or_default(),
                KeyCode::Up => key_positions("up").unwrap_or_default(),
                KeyCode::Down => key_positions("down").unwrap_or_default(),
                _ => continue,
            };
            match k.kind {
                KeyEventKind::Release => {
                    if lane.as_ref().is_some_and(|(chord, _)| *chord == chords) {
                        for &(row, bit) in &chords {
                            machine.bus.set_key(row, bit, false);
                        }
                        lane = None;
                    }
                }
                KeyEventKind::Repeat => match lane.as_ref() {
                    Some((chord, _)) if *chord == chords => {
                        lane = Some((chord.clone(), frame + HOLD_FRAMES))
                    }
                    _ => queue.push_back(chords),
                },
                _ => queue.push_back(chords),
            }
            if matches!(k.code, KeyCode::Enter) || (ctrl && matches!(k.code, KeyCode::Char('j'))) {
                // ENTER stores the line and the editor starts a K-mode line.
                k_mode = true;
            }
        }
        if graphics {
            // M6b: the picture as real pixels — the headless screenshot's
            // own RGB frame (border included) out as the kitty protocol on
            // kitty, a colour sixel elsewhere, letterboxed to the cells.
            let pixels = render_frame(&machine.bus, frame);
            let (cols, rows) = crossterm::terminal::size().unwrap_or((80, 24));
            let stream = if crate::graphics::is_kitty() {
                crate::graphics::spectrum_kitty_frame(&pixels, FRAME_W, FRAME_H, cols, rows)
            } else {
                crate::graphics::spectrum_sixel_frame(&pixels, FRAME_W, FRAME_H, cols, rows)
            };
            if !stream.is_empty() {
                out.write_all(&stream)
                    .and_then(|()| out.flush())
                    .map_err(|_| "terminal write error".to_string())?;
            }
        } else {
            redraw(&machine, out, frame, &mut shown)?;
        }
        if !paced && pairs.as_ref().is_some_and(|p| p.done()) {
            // The tape is done: from this frame on the machine runs at its
            // own rate (the pacer's first wait resyncs to now — no burst).
            paced = true;
        }
        if paced {
            pacer.wait();
        }
    }
}

/// The cell's SGR: the palette RGB as truecolor (`38;2`/`48;2`), the machine's
/// own colours on any terminal that carries them. 16-colour SGR indices ride
/// the terminal's xterm-order palette instead — QA 2026-12-19: the red planet
/// rendered green and the magenta dome yellow in tmux.
pub fn cell_sgr(cell: &BlockCell) -> String {
    let pal = if cell.bright { PALETTE_BRIGHT } else { PALETTE };
    let (ir, ig, ib) = pal[usize::from(cell.ink)];
    let (pr, pg, pb) = pal[usize::from(cell.paper)];
    format!("\x1b[0;38;2;{ir};{ig};{ib};48;2;{pr};{pg};{pb}m")
}

/// Emit the cells whose picture changed (glyph, ink, paper, bright): one
/// cursor positioning plus one colour per cell. The picture is the machine's
/// real screen — the bitmap's pixels in the attribute colours — as coloured
/// text blocks ([`block_grid`]), the same picture the headless screenshot
/// draws.
fn redraw(
    machine: &SpectrumMachine,
    out: &mut std::io::Stdout,
    frame: u64,
    shown: &mut [u32],
) -> Result<(), String> {
    let grid = block_grid(&machine.bus, frame);
    let mut buf = String::new();
    for (idx, cell) in grid.iter().enumerate() {
        let key = cell.glyph as u32
            | (u32::from(cell.ink) << 8)
            | (u32::from(cell.paper) << 11)
            | (u32::from(cell.bright) << 14);
        if shown[idx] == key {
            continue;
        }
        shown[idx] = key;
        let cy = idx / BLOCK_COLS;
        let cx = idx % BLOCK_COLS;
        buf.push_str(&format!("\x1b[{};{}H", cy + 1, cx + 1));
        buf.push_str(&cell_sgr(cell));
        buf.push(cell.glyph);
    }
    if buf.is_empty() {
        return Ok(());
    }
    out.write_all(buf.as_bytes())
        .and_then(|()| out.flush())
        .map_err(|_| "terminal write error".to_string())
}
