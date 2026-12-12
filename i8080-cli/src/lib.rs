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
//! none dropped or merged.

/// Braille grid: 224x256 pixels in 2x4-dot cells = 112 columns x 64 rows
/// (GOAL.md "Display in a terminal").
pub const GRID_COLS: usize = 112;
pub const GRID_ROWS: usize = 64;

/// The Space Invaders machine: 8080 CPU + SiBus, paced a frame at a time.
pub struct Machine {
    pub cpu: i8080_core::Cpu,
    pub bus: i8080_core::SiBus,
}

impl Machine {
    /// A machine with `rom` loaded at 0000h, as after power-on.
    pub fn new(rom: &[u8]) -> Machine {
        Machine {
            cpu: i8080_core::Cpu::new(),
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

/// Fit the braille picture to a terminal of `cols` x `rows` characters: the
/// status line owns the last terminal row, so the picture area is
/// `rows - 1` rows tall. Each display cell shows the union (braille-dot OR)
/// of the picture region it represents: the rows and columns are partitioned
/// into consecutive bands, so no grid row or column is ever skipped — the
/// ship at the bottom (grid rows 55-56: cannon row 55, bar row 56) stays
/// visible on any terminal size (GOAL "fills the terminal, centred"). At the
/// standard 112x65 layout every band is one cell and the picture is the
/// identity; a larger terminal repeats cells (scaling up) so every grid row
/// and column still appears. Degenerate sizes (0 rows/cols, or 1 row =
/// status only) return an empty picture; the caller decides what to draw
/// there. Non-braille characters contribute no dots (the renderer only
/// produces U+2800..U+28FF).
pub fn fit_grid(grid: &[Vec<char>], cols: u16, rows: u16) -> Vec<Vec<char>> {
    let screen_rows = rows.saturating_sub(1) as usize;
    let cols = cols as usize;
    if screen_rows == 0 || cols == 0 {
        return Vec::new();
    }
    (0..screen_rows)
        .map(|r| {
            let y0 = band_start(r, screen_rows, GRID_ROWS);
            let y1 = band_end(r, screen_rows, GRID_ROWS);
            (0..cols)
                .map(|c| {
                    let x0 = band_start(c, cols, GRID_COLS);
                    let x1 = band_end(c, cols, GRID_COLS);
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
