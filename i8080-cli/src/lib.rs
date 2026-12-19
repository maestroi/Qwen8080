//! i8080-cli library: the Space Invaders machine driver and the braille
//! renderer (M10). The `i8080` binary (src/main.rs) is the terminal front
//! end; this module holds the parts the integration tests drive headless.
//!
//! The machine runs a frame at a time: one frame is up to `SI_FRAME_CYCLES`
//! (33,280 = 1.9968 MHz / 60 fps, GOAL.md) of 8080 work, with the bus's two
//! interrupts served when the program has them enabled. The renderer turns
//! the video RAM into the upright 224x256 picture in braille 2x4 cells
//! (112 columns x 64 rows): video byte 2400 is the lower-left corner and
//! 3FFF the upper-right (GOAL.md), each byte's bit i is braille dot i+1
//! (Unicode: U+2800 + byte), so every pixel is one dot — 112*64*8 = 224*256,
//! none dropped or merged. M12 adds the headless proof: scripted key events
//! run N frames without a terminal and the final picture is written as a
//! 224x256 grayscale PNG (`run_headless`).

use std::path::Path;

pub mod basic;
pub mod boot;
pub mod disk;
pub mod graphics;
pub mod mkdisk;
pub mod spectrum;
pub mod tape_feed;
pub mod tape_tap;

/// Braille grid: 224x256 pixels in 2x4-dot cells = 112 columns x 64 rows
/// (GOAL.md "Display in a terminal").
pub const GRID_COLS: usize = 112;
pub const GRID_ROWS: usize = 64;

/// The Space Invaders machine: a CPU (8080 by default, Z80 with `--cpu z80`)
/// + SiBus, paced a frame at a time.
pub struct Machine {
    pub cpu: i8080_core::Cpu,
    pub bus: i8080_core::SiBus,
}

impl Machine {
    /// A machine with `rom` loaded at 0000h, as after power-on (8080).
    pub fn new(rom: &[u8]) -> Machine {
        Machine::with_kind(rom, i8080_core::CpuKind::I8080)
    }

    /// The same machine on the selected core (`play --cpu z80`): the bus is
    /// CPU-agnostic and the frame budget counts cycles, so both cores pace
    /// the game identically; the Z80 core runs 8080 code unchanged.
    pub fn with_kind(rom: &[u8], kind: i8080_core::CpuKind) -> Machine {
        Machine {
            cpu: i8080_core::Cpu::with_kind(kind),
            bus: i8080_core::SiBus::new(rom),
        }
    }

    /// Step until `cycles` cycles have been consumed. Interrupts are served
    /// when the program has them enabled (DI/EI): the bus queues 0xCF (RST 1,
    /// to 0008h) at video line 96 and 0xD7 (RST 2, to 0010h) at the end of
    /// the picture; each is acknowledged like the RST the hardware fetches.
    pub fn run_budget(&mut self, cycles: u64) {
        let start = self.cpu.cycles();
        while self.cpu.cycles().wrapping_sub(start) < cycles {
            if self.cpu.int_enabled() {
                if let Some(vec) = self.bus.take_irq() {
                    let target = if vec == 0xCF { 0x0008 } else { 0x0010 };
                    self.cpu.int_ack(&mut self.bus, target);
                    self.bus.note_cycles(self.cpu.cycles());
                    continue;
                }
            }
            self.cpu.step(&mut self.bus);
            self.bus.note_cycles(self.cpu.cycles());
        }
    }

    /// One video frame: up to SI_FRAME_CYCLES (about 33k) of machine work —
    /// the real machine's pace at 60 fps, not a slideshow.
    pub fn frame(&mut self) {
        self.run_budget(i8080_core::SI_FRAME_CYCLES);
    }
}

/// Fit the braille picture to a terminal of `cols` x `rows` characters while
/// keeping its aspect — a letterbox, not a stretch: one uniform scale for
/// both axes, the limiting axis fills the terminal and the spare axis is
/// centred with blank cells. The status line owns the last terminal row, so
/// the picture area is `rows - 1` rows tall. At the standard 112x65 layout
/// every band is one cell and the picture is the identity; a larger terminal
/// repeats cells (the limiting axis is fully covered, so every grid row
/// appears at least once and the ship's bottom rows stay at the bottom of
/// the picture area). Degenerate sizes (0 rows/cols, or 1 row = status only)
/// return an empty picture; the caller decides what to draw there.
/// Non-braille characters contribute no dots (the renderer only produces
/// U+2800..U+28FF); the letterbox padding is U+2800 (blank).
pub fn fit_grid(grid: &[Vec<char>], cols: u16, rows: u16) -> Vec<Vec<char>> {
    let screen_rows = rows.saturating_sub(1) as usize;
    let cols = cols as usize;
    if screen_rows == 0 || cols == 0 {
        return Vec::new();
    }
    // The picture keeps its 112:64 aspect: the limiting axis fills, the
    // spare axis is centred (blank padding outside the picture area).
    let (pic_cols, pic_rows, x_off, y_off) = if cols * GRID_ROWS <= screen_rows * GRID_COLS {
        let pr = ((cols * GRID_ROWS + GRID_COLS / 2) / GRID_COLS).min(screen_rows);
        (cols, pr, 0, (screen_rows - pr) / 2)
    } else {
        let pc = ((screen_rows * GRID_COLS + GRID_ROWS / 2) / GRID_ROWS).min(cols);
        (pc, screen_rows, (cols - pc) / 2, 0)
    };
    (0..screen_rows)
        .map(|r| {
            let in_pic = r >= y_off && r < y_off + pic_rows;
            let ry = r.saturating_sub(y_off);
            let y0 = band_start(ry, pic_rows, GRID_ROWS);
            let y1 = band_end(ry, pic_rows, GRID_ROWS);
            (0..cols)
                .map(|c| {
                    if !in_pic || c < x_off || c >= x_off + pic_cols {
                        return '\u{2800}';
                    }
                    let rx = c - x_off;
                    let x0 = band_start(rx, pic_cols, GRID_COLS);
                    let x1 = band_end(rx, pic_cols, GRID_COLS);
                    let mut acc = 0u8;
                    for gy in y0..y1 {
                        if let Some(row) = grid.get(gy) {
                            for gx in x0..x1 {
                                if let Some(&ch) = row.get(gx) {
                                    if (0x2800..=0x28FF).contains(&(ch as u32)) {
                                        acc |= (ch as u32 - 0x2800) as u8;
                                    }
                                }
                            }
                        }
                    }
                    char::from_u32(0x2800 + u32::from(acc)).unwrap_or('\u{2800}')
                })
                .collect()
        })
        .collect()
}

/// First source index of the band display index `i` covers in an axis of
/// `span` display steps over `size` source steps (floor partition).
fn band_start(i: usize, span: usize, size: usize) -> usize {
    let v = i * size / span;
    v.min(size.saturating_sub(1))
}

/// End (exclusive) of the band: the next band's start, or the axis end for
/// the last step. An empty band (upsampling, where the next start has not
/// advanced) repeats its single source index, so no source index is skipped.
fn band_end(i: usize, span: usize, size: usize) -> usize {
    let y0 = band_start(i, span, size);
    let end = if i + 1 >= span {
        size
    } else {
        band_start(i + 1, span, size)
    };
    end.max(y0 + 1).min(size)
}

/// Render the machine's video RAM as the upright braille grid: 64 rows
/// (top to bottom) x 112 columns. Display cell (cx, cy) reads VRAM row
/// `63 - cy` (byte 2400 = lower-left corner, 3FFF = upper-right, GOAL.md),
/// and the byte's bits are the cell's eight dots (bit i = dot i+1, so the
/// character is U+2800 + byte).
pub fn render_grid(bus: &i8080_core::SiBus) -> Vec<Vec<char>> {
    (0..GRID_ROWS)
        .map(|cy| {
            (0..GRID_COLS)
                .map(|cx| {
                    let addr = 0x2400 + ((GRID_ROWS - 1 - cy) * GRID_COLS + cx) as u16;
                    char::from_u32(0x2800 + u32::from(bus.vram(addr))).unwrap_or(' ')
                })
                .collect()
        })
        .collect()
}

// ---- M12: headless proof without a terminal (GOAL.md success 7) ------------

/// One scripted key event from a keys.txt file: a port-1 pulse queued before
/// the given frame number runs. keys.txt has one line per event:
/// `<frame> <key> <press|release>`.
pub struct HeadlessEvent {
    pub frame: u64,
    pub bits: u8,
}

/// Port-1 key names of keys.txt (GOAL.md's bit layout), case-insensitive.
/// `press` queues the pulse; `release` ends the hold — the pulse is one-shot
/// (consumed by the game's next IN 1), so a release queues nothing more.
fn key_bits(name: &str) -> Option<u8> {
    match name.to_ascii_lowercase().as_str() {
        "coin" | "c" => Some(0x01),         // bit 0 coin
        "2p" | "2" => Some(0x02),           // bit 1 2P start
        "start" | "1" | "1p" => Some(0x04), // bit 2 1P start
        "fire" | "space" => Some(0x10),     // bit 4 fire
        "left" | "a" => Some(0x20),         // bit 5 left
        "right" | "d" => Some(0x40),        // bit 6 right
        _ => None,
    }
}

/// Parse a keys.txt file: one event per line, blank lines ignored. An error
/// names the file, the line and the problem (the CLI's one-line report).
pub fn parse_keys_file(path: &Path) -> Result<Vec<HeadlessEvent>, String> {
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
        let bits =
            key_bits(fields[1]).ok_or_else(|| bad(format!("unknown key '{}'", fields[1])))?;
        match fields[2].to_ascii_lowercase().as_str() {
            "press" => events.push(HeadlessEvent { frame, bits }),
            "release" => {} // one-shot pulse already covers the tap; nothing to queue
            other => return Err(bad(format!("expected 'press' or 'release', got '{other}'"))),
        }
    }
    Ok(events)
}

/// Headless play: run `frames` machine frames, applying the scripted key
/// events (from keys.txt, if given) before each frame runs, then write the
/// final picture as a 224x256 grayscale PNG — every braille cell becomes its
/// 2x4 dots, so no pixel is dropped or merged. No terminal is touched;
/// errors are strings for the CLI's one-line report.
pub fn run_headless(
    rom: &[u8],
    frames: u64,
    screenshot: &Path,
    keys: Option<&Path>,
    kind: i8080_core::CpuKind,
) -> Result<(), String> {
    let mut events = match keys {
        Some(p) => parse_keys_file(p)?,
        None => Vec::new(),
    };
    events.sort_by_key(|e| e.frame);
    let mut machine = Machine::with_kind(rom, kind);
    for frame in 1..=frames {
        for ev in events.iter().filter(|e| e.frame == frame) {
            machine.bus.set_inputs(ev.bits);
        }
        machine.frame();
    }
    let grid = render_grid(&machine.bus);
    let pixels = screenshot_pixels(&grid);
    write_png_grayscale(
        screenshot,
        GRID_COLS as u32 * 2,
        GRID_ROWS as u32 * 4,
        &pixels,
    )
    .map_err(|e| format!("{}: cannot write: {e}", screenshot.display()))
}

/// The braille grid as 224x256 pixels (row 0 = top), 0 = dot on, 255 = off:
/// cell (cx, cy) covers pixels (2cx..2cx+2, 4cy..4cy+4); bit i of the cell
/// is braille dot i+1 — dots 1-4 the left column top to bottom, 5-8 the
/// right — so the pixel at (dx, dy) inside the cell is bit `dx*4 + dy`.
/// Public because the `--graphics` renderers (sixel and kitty) draw the
/// same picture.
pub fn screenshot_pixels(grid: &[Vec<char>]) -> Vec<u8> {
    let w = GRID_COLS * 2;
    let mut out = vec![255u8; GRID_ROWS * 4 * w];
    for (cy, row) in grid.iter().enumerate() {
        for (cx, &ch) in row.iter().enumerate() {
            let byte = (ch as u32 - 0x2800) as u8; // renderer only makes U+2800..U+28FF
            for dy in 0..4u32 {
                for dx in 0..2u32 {
                    if (byte >> (dx * 4 + dy)) & 1 != 0 {
                        out[(cy * 4 + dy as usize) * w + cx * 2 + dx as usize] = 0;
                    }
                }
            }
        }
    }
    out
}

/// Write `pixels` (w*h bytes, 8-bit grayscale, row-major) as a non-interlaced
/// PNG: IHDR + IDAT + IEND, filter 0 per row, the zlib stream hand-rolled
/// from stored (uncompressed) deflate blocks — the dependency policy allows
/// no compression crate. checks/png.py reads the output back independently.
fn write_png_grayscale(path: &Path, w: u32, h: u32, pixels: &[u8]) -> std::io::Result<()> {
    std::fs::write(path, png_grayscale(w, h, pixels))
}

/// The PNG bytes for `pixels` — public so tests and scripts can read the
/// headless picture back; the kitty protocol path sends raw RGB, not this.
pub fn png_grayscale(w: u32, h: u32, pixels: &[u8]) -> Vec<u8> {
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.push(8); // bit depth
    ihdr.push(0); // color type: grayscale
    ihdr.push(0); // compression: deflate
    ihdr.push(0); // filter method: adaptive (every row uses filter 0)
    ihdr.push(0); // interlace: none
    let stride = w as usize;
    let mut raw = Vec::with_capacity(h as usize * (stride + 1));
    for row in pixels.chunks(stride) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    out.extend_from_slice(&png_chunk(b"IHDR", &ihdr));
    out.extend_from_slice(&png_chunk(b"IDAT", &zlib_stored(&raw)));
    out.extend_from_slice(&png_chunk(b"IEND", &[]));
    out
}

/// The PNG bytes for `pixels` (w*h*3 bytes, RGB, row-major) — the Spectrum
/// picture's own format: the headless screenshot and the kitty graphics
/// protocol both send this RGB, never the grayscale of the braille path.
pub fn png_rgb(w: u32, h: u32, rgb: &[u8]) -> Vec<u8> {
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
    out.extend_from_slice(&png_chunk(b"IHDR", &ihdr));
    out.extend_from_slice(&png_chunk(b"IDAT", &zlib_stored(&raw)));
    out.extend_from_slice(&png_chunk(b"IEND", &[]));
    out
}

/// One PNG chunk: length, type, data, CRC32 over type+data.
pub(crate) fn png_chunk(typ: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(12 + data.len());
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(typ);
    out.extend_from_slice(data);
    out.extend_from_slice(&crc32(&out[4..]).to_be_bytes());
    out
}

/// CRC-32 (the PNG/IEEE polynomial, reflected), table built per call — the
/// chunks are few and small.
fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, slot) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
        *slot = c;
    }
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc = table[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

/// Adler-32 of the uncompressed stream (the zlib trailer).
fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &x in data {
        a = (a + x as u32) % 65_521;
        b = (b + a) % 65_521;
    }
    (b << 16) | a
}

/// A zlib stream carrying `raw` as stored (uncompressed) deflate blocks.
pub(crate) fn zlib_stored(raw: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01]; // CMF/FLG: deflate, 32K window, check ok
    let blocks: Vec<&[u8]> = raw.chunks(0xFFFF).collect();
    if blocks.is_empty() {
        // never happens for a real picture, but a stored stream must carry at
        // least one (final) block even for empty input
        out.extend_from_slice(&[1, 0, 0, 0xFF, 0xFF]);
    }
    for (i, block) in blocks.iter().enumerate() {
        let last = i + 1 == blocks.len();
        out.push(u8::from(last)); // BFINAL, BTYPE=00 (stored)
        let len = block.len() as u16;
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes()); // NLEN
        out.extend_from_slice(block);
    }
    out.extend_from_slice(&adler32(raw).to_be_bytes());
    out
}
