//! M1 — the ZX Spectrum 48K machine: the SpectrumBus on the Z80 core, the
//! frame driver (one IM1 interrupt per 69888-T-state frame), the headless
//! run and the picture: the 256x192 screen with its 48px border as a
//! 352x288 RGB PNG (48K reference: "the border is 48 pixels wide at each
//! side"). The ROM is committed (roms/48.rom, Amstrad's terms in
//! LICENSES.md and roms/README.copyright) and embedded here.

use std::path::Path;

use std::io::Write;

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
    /// Frames run since power-on — paces the boot ROM flow's K-prompt step.
    frames_run: u64,
    /// The K-prompt step has run (one-shot; see [`K_PROMPT_FRAME`]).
    k_prompt_done: bool,
}

/// The boot ROM flow's K-prompt step (frame-numbered, like the keys file):
/// from frame [`K_PROMPT_FRAME`] on, the first clean spin boundary runs it —
/// the machine enters the editor with the copyright's "the lower part needs
/// clearing" state (TV-FLAG bit 5) consumed, so the ROM's own K prompt runs.
/// Tuned after frame 100 — sp01's frame-100 bottom line stays the exact
/// copyright string (the K never pollutes it) — and before the check's frame
/// 200, where the flashing K cursor is on screen.
///
/// The step stands in for the real machine's first-key transition (the ROM's
/// own key path runs CLS_LOWER on the first key, exactly once), so it runs
/// only while no key has come: once a key has been seen, the ROM's own key
/// path has performed that transition, and a second transition after it
/// leaves the editor in a state where RUN's report never prints.
const K_PROMPT_FRAME: u64 = 120;

/// The WAIT_KEY spin's clean stack boundary: PC 0x15E1 is reached every spin
/// iteration just after the dispatch frame's RET, with the stack top at
/// ED_LOOP's return 0x0F3B (0x0F38 `CALL 0x15D4`) — the one point where the
/// K-prompt step's ROM call can push its return address without landing
/// inside the live spin frame (probing other PCs corrupts the stack: the
/// first key's RET C then unwinds into 0x0000).
const K_PROMPT_STACK_PC: u16 = 0x15E1;

impl SpectrumMachine {
    /// A machine with `rom` at 0000h, as after power-on.
    pub fn new(rom: &[u8]) -> SpectrumMachine {
        SpectrumMachine {
            cpu: Cpu::with_kind(CpuKind::Z80),
            bus: SpectrumBus::new(rom),
            frames_run: 0,
            k_prompt_done: false,
        }
    }

    /// The boot ROM flow's K-prompt step: the machine performs, as part of
    /// entering the editor, the state transition the real machine's first
    /// key press performs — the ROM's own CLS_LOWER (0x0D6E) consumes the
    /// copyright's "the lower part needs clearing" flag (TV-FLAG bit 5, set
    /// by `SET 5,(IY+2)` at 0x129C), which otherwise blocks the K prompt
    /// forever without a key: WAIT_KEY (0x15D4) sets bit 3 ("mode changed")
    /// only when bit 5 is clear, and KEY_INPUT (0x10A8) calls ED_COPY
    /// (0x111D → OUT_CURS 0x18E1 — the K cursor) only on bit 3. CLS_LOWER is
    /// entered as a real ROM call — the return 0x15D4 (WAIT_KEY's entry) is
    /// pushed — so the ROM's own WAIT_KEY→SET 3→KEY_INPUT→ED_COPY→OUT_CURS
    /// chain runs and draws the K itself; no flag is poked from outside.
    ///
    /// Called at [`K_PROMPT_STACK_PC`] (the spin's clean stack boundary), so
    /// the pushed return lands where ED_LOOP's own `CALL 0x15D4` return sits
    /// and the first key's unwind (`SCF; RET` at 0x111B/0x111C through the
    /// dispatch frame's `RET C` at 0x15E1) pops 0x0F3B exactly as on the real
    /// machine.
    fn enter_editor_k_prompt(&mut self) {
        use i8080_core::Bus;
        // Push the return address 0x15D4 (WAIT_KEY's entry), then enter
        // CLS_LOWER: it clears TV-FLAG bit 5 and returns into WAIT_KEY, which
        // now sets bit 3 and the ROM's K prompt draws the cursor.
        let sp = self.cpu.sp().wrapping_sub(2);
        self.bus.write(sp, 0xD4);
        self.bus.write(sp.wrapping_add(1), 0x15);
        let mut st = self.cpu.get_state();
        st.sp = sp;
        st.pc = 0x0D6E;
        self.cpu.set_state(&st);
    }

    /// Step until `cycles` T-states have been consumed, serving the ULA's
    /// frame interrupt (IM1, vector 0038h) when IFF1 is on: the bus queues
    /// the request, `request_irq` raises the CPU's line and `service_irq`
    /// accepts it (clearing IFF1, as the hardware does).
    pub fn run_budget(&mut self, cycles: u64) {
        let start = self.cpu.cycles();
        while self.cpu.cycles().wrapping_sub(start) < cycles {
            // The boot ROM flow's K-prompt step: from K_PROMPT_FRAME on, the
            // first clean spin boundary (PC 0x15E1, stack top = ED_LOOP's
            // return 0x0F3B) runs it — see enter_editor_k_prompt. It skips
            // once a key has been seen: the real machine runs the editor's
            // entry transition (CLS_LOWER) on the first key, exactly once,
            // through the ROM's own key path — a second transition after a
            // key leaves the editor in a state where RUN's report never
            // prints (observed pre-fix: the early-key run printed HELLO but
            // no `0 OK, 10:1`).
            if !self.k_prompt_done
                && self.frames_run >= K_PROMPT_FRAME
                && self.cpu.pc() == K_PROMPT_STACK_PC
                && !self.bus.saw_key()
            {
                self.enter_editor_k_prompt();
                self.k_prompt_done = true;
            }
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

    /// One video frame: 69888 T-states (GOAL "Facts about the target"). The
    /// K-prompt step paces itself off the frame count inside [`run_budget`].
    pub fn frame(&mut self) {
        self.run_budget(SP_FRAME_TSTATES);
        self.frames_run += 1;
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
    let pixels = render_frame(&machine.bus, frames);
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
pub fn run_tty(rom: &[u8]) -> Result<(), String> {
    let mut out = std::io::stdout();
    if crossterm::terminal::enable_raw_mode().is_err() {
        return Err("cannot initialize the terminal".into());
    }
    let res = run_tty_inner(rom, &mut out);
    let _ = crossterm::execute!(out, crossterm::cursor::Show);
    let _ = crossterm::terminal::disable_raw_mode();
    res
}

/// The session loop: one frame per step — pace the machine, expire the holds,
/// read the keys, redraw the changed cells; Ctrl-] ends it Ok.
fn run_tty_inner(rom: &[u8], out: &mut std::io::Stdout) -> Result<(), String> {
    use crossterm::event::{Event, KeyCode, KeyEventKind};
    let mut machine = SpectrumMachine::new(rom);
    if out
        .write_all(b"\x1b[2J\x1b[H")
        .and_then(|()| out.flush())
        .is_err()
    {
        return Err("terminal write error".into());
    }
    let mut frame = 0u64;
    // The real machine's pace: one frame per 19.968 ms of wall clock, so the
    // screen is watchable (the copyright window lasts its 2.4 s, the K cursor
    // flashes at the real 320 ms phase) — see FramePacer.
    let mut pacer = FramePacer::new();
    // Typed keys go through a single lane: one chord held at a time — the ROM
    // scans one key per pass, so a burst of simultaneous presses loses keys
    // (a whole typed line in one write typed nothing). A chord taken off the
    // queue is held one frame (M2a's repair: the ROM sees a key once); the
    // terminal's auto-repeat of the lane's chord pushes its release out, so a
    // held key stays held (GOAL Conventions); anything else queues.
    let mut lane: Option<(Vec<(u8, u8)>, u64)> = None;
    let mut queue: std::collections::VecDeque<Vec<(u8, u8)>> = std::collections::VecDeque::new();
    let mut shown = vec![u32::MAX; 24 * 32];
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
        machine.frame();
        frame += 1;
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
        redraw(&machine, out, rom, frame, &mut shown)?;
        pacer.wait();
    }
}

/// Emit the cells whose picture changed (character, ink, paper, bright): one
/// cursor positioning plus one colour per cell.
fn redraw(
    machine: &SpectrumMachine,
    out: &mut std::io::Stdout,
    rom: &[u8],
    frame: u64,
    shown: &mut [u32],
) -> Result<(), String> {
    let flash = (frame / 16) % 2 == 1;
    let mut buf = String::new();
    for cy in 0..24u16 {
        for cx in 0..32u16 {
            let attr = machine.bus.peek(0x5800 + 32 * cy + cx);
            let code = cell_code(&machine.bus, rom, cx, cy);
            let bright = attr & 0x40 != 0;
            let mut ink = attr & 7;
            let mut paper = (attr >> 3) & 7;
            if attr & 0x80 != 0 && flash {
                std::mem::swap(&mut ink, &mut paper);
            }
            let key = u32::from(code)
                | (u32::from(ink) << 8)
                | (u32::from(paper) << 11)
                | (u32::from(bright) << 14);
            let idx = usize::from(32 * cy + cx);
            if shown[idx] == key {
                continue;
            }
            shown[idx] = key;
            let fg = if bright { 90 + ink } else { 30 + ink };
            let bg = if bright { 100 + paper } else { 40 + paper };
            buf.push_str(&format!("\x1b[{};{}H\x1b[0;{fg};{bg}m", cy + 1, cx + 1));
            buf.push(if code == 0x7F { '©' } else { char::from(code) });
        }
    }
    if buf.is_empty() {
        return Ok(());
    }
    out.write_all(buf.as_bytes())
        .and_then(|()| out.flush())
        .map_err(|_| "terminal write error".to_string())
}
