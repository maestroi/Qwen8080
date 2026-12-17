//! M1 — the ZX Spectrum 48K machine: the SpectrumBus on the Z80 core, the
//! frame driver (one IM1 interrupt per 69888-T-state frame), the headless
//! run and the picture: the 256x192 screen with its 48px border as a
//! 352x288 RGB PNG (48K reference: "the border is 48 pixels wide at each
//! side"). The ROM is committed (roms/48.rom, Amstrad's terms in
//! LICENSES.md and roms/README.copyright) and embedded here.

use std::path::Path;

use i8080_core::{Cpu, CpuKind, SpectrumBus, SP_FRAME_TSTATES};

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
}

impl SpectrumMachine {
    /// A machine with `rom` at 0000h, as after power-on.
    pub fn new(rom: &[u8]) -> SpectrumMachine {
        SpectrumMachine {
            cpu: Cpu::with_kind(CpuKind::Z80),
            bus: SpectrumBus::new(rom),
        }
    }

    /// Step until `cycles` T-states have been consumed, serving the ULA's
    /// frame interrupt (IM1, vector 0038h) when IFF1 is on: the bus queues
    /// the request, `request_irq` raises the CPU's line and `service_irq`
    /// accepts it (clearing IFF1, as the hardware does).
    pub fn run_budget(&mut self, cycles: u64) {
        let start = self.cpu.cycles();
        while self.cpu.cycles().wrapping_sub(start) < cycles {
            if self.cpu.int_enabled() && self.bus.take_irq().is_some() {
                self.cpu.request_irq(0x38);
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
/// attributes at 0x5800: paper = bits 3-5, ink = bits 0-2, bright = bit 6;
/// the flash bit is M6a's) inside the border colour.
pub fn render_frame(bus: &SpectrumBus) -> Vec<u8> {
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
            let paper = if bright { PALETTE_BRIGHT } else { PALETTE }[usize::from((attr >> 3) & 7)];
            let ink = if bright { PALETTE_BRIGHT } else { PALETTE }[usize::from(attr & 7)];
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

/// One scripted key event from a keys.txt file: `<frame> <key> <press|
/// release>` — a key stays pressed until its release (the terminal's
/// auto-repeat holds it down, GOAL "Conventions"). A chord key expands to
/// one event per key, modifier first.
#[derive(Debug)]
pub struct KeyEvent {
    pub frame: u64,
    pub row: u8,
    pub bit: u8,
    pub pressed: bool,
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
        "space" => (7, 0),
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
        let positions =
            key_positions(fields[1]).ok_or_else(|| bad(format!("unknown key '{}'", fields[1])))?;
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
        for ev in events.iter().filter(|e| e.frame == frame) {
            machine.bus.set_key(ev.row, ev.bit, ev.pressed);
        }
        machine.frame();
    }
    let pixels = render_frame(&machine.bus);
    png_rgb(screenshot, FRAME_W, FRAME_H, &pixels)
        .map_err(|e| format!("{}: cannot write: {e}", screenshot.display()))
}

/// Write `rgb` (w*h*3 bytes) as a non-interlaced 8-bit RGB PNG: IHDR +
/// IDAT + IEND, filter 0 per row, the zlib stream of stored (uncompressed)
/// deflate blocks — the same hand-rolled writer the grayscale screenshots
/// use (the dependency policy allows no compression crate).
fn png_rgb(path: &Path, w: u32, h: u32, rgb: &[u8]) -> std::io::Result<()> {
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.push(8); // bit depth
    ihdr.push(2); // colour type: RGB
    ihdr.push(0); // compression: deflate
    ihdr.push(0); // filter method
    ihdr.push(0); // interlace: none
    let stride = (w * 3) as usize;
    let mut raw = Vec::with_capacity(h as usize * (stride + 1));
    for row in rgb.chunks(stride) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    out.extend_from_slice(&crate::png_chunk(b"IHDR", &ihdr));
    out.extend_from_slice(&crate::png_chunk(b"IDAT", &crate::zlib_stored(&raw)));
    out.extend_from_slice(&crate::png_chunk(b"IEND", &[]));
    std::fs::write(path, out)
}
