//! The optional pixel renderer behind `play --graphics`: the braille grid as
//! real pixels, so a terminal with a graphics protocol shows the machine's
//! 224x256 picture at its true aspect instead of braille cells. Two emitters,
//! picked by `TERM` (the only detection this repo does — support is patchy):
//! kitty gets its own APC protocol (`kitty_frame`), everything else gets
//! sixel (`sixel_frame`, what xterm -six, foot and tmux speak). Nothing
//! auto-enables: the flag is the contract, and terminals without a protocol
//! keep the braille path untouched.

use crate::{png_grayscale, screenshot_pixels, GRID_COLS, GRID_ROWS};

/// One braille cell is 2x4 pixels, so the picture is 224x256.
const PIX_W: usize = GRID_COLS * 2;
const PIX_H: usize = GRID_ROWS * 4;

/// True when TERM names kitty (`xterm-kitty` and friends): kitty ignores
/// sixel entirely and speaks its own protocol instead.
pub fn is_kitty() -> bool {
    std::env::var("TERM")
        .map(|t| t.contains("kitty"))
        .unwrap_or(false)
}

/// One APC frame in the kitty terminal graphics protocol, mirroring what
/// `kitten icat` emits in control: `a=T,q=2,f=100,t=f` with the PNG written
/// to a per-process temp file (written to a `.tmp` then renamed, so kitty
/// never reads a half frame) and the APC payload just the base64 of its path
/// — no inline payload, no chunking: inline chunked sends of both f=100 and
/// f=24 drew nothing in kitty while icat's file transfer drew instantly, so
/// the file path is the whole trick (and the placement anchoring at the
/// cursor is why the caller must home first). `c` x `r` scales the picture
/// to the picture area letterboxed, aspect kept by the terminal. `q=2` keeps
/// the terminal from answering into our raw-mode key stream (icat uses it
/// too). Placements stack identically at home; the quota evicts old ones.
// shortcut: t=f needs the terminal to share a filesystem (local kitty: yes;
// over SSH the path is remote and unreadable — graphics simply does not draw).
pub fn kitty_frame(grid: &[Vec<char>], cols: u16, rows: u16) -> Vec<u8> {
    let path = std::env::temp_dir().join(format!("i8080-kitty-{}.png", std::process::id()));
    let png = png_grayscale(PIX_W as u32, PIX_H as u32, &screenshot_pixels(grid));
    let tmp = path.with_extension("png.tmp");
    if std::fs::write(&tmp, &png)
        .and_then(|()| std::fs::rename(&tmp, &path))
        .is_err()
    {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(96);
    out.extend_from_slice(b"\x1b_Ga=T,q=2,f=100,t=f,s=");
    out.extend_from_slice(PIX_W.to_string().as_bytes());
    out.extend_from_slice(b",v=");
    out.extend_from_slice(PIX_H.to_string().as_bytes());
    out.extend_from_slice(format!(",c={},r={}", cols, rows.saturating_sub(1)).as_bytes());
    out.extend_from_slice(b";");
    out.extend_from_slice(&base64(path.to_string_lossy().as_bytes()));
    out.extend_from_slice(b"\x1b\\");
    out
}

/// Standard base64 with padding — the protocol's only encoding.
fn base64(data: &[u8]) -> Vec<u8> {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::with_capacity(data.len().div_ceil(3) * 4);
    for t in data.chunks(3) {
        let t0 = t[0];
        let t1 = t.get(1).copied().unwrap_or(0);
        let t2 = t.get(2).copied().unwrap_or(0);
        out.push(T[(t0 >> 2) as usize]);
        out.push(T[(((t0 & 3) << 4) | (t1 >> 4)) as usize]);
        out.push(if t.len() > 1 {
            T[(((t1 & 15) << 2) | (t2 >> 6)) as usize]
        } else {
            b'='
        });
        out.push(if t.len() > 2 {
            T[(t2 & 63) as usize]
        } else {
            b'='
        });
    }
    out
}

/// The whole sixel frame for one grid: home, DCS sixel with a black (register
/// 0) and a white (register 1) color, the picture upscaled by `k` — chosen so
/// it fills `cols x rows` cells at an assumed 8x16 cell size (the status line
/// owns the last row), clamped 1..=6 — then the string terminator. Each band
/// goes out as two color planes: `#0` paints the whole band black (so a
/// frame's background never ghosts the next), `$` overprints it, `#1` paints
/// the lit pixels white; bit 0 of a sixel is its top pixel (VT3xx graphics
/// manual). No screen clear between frames: the black plane repaints the
/// background each frame, so nothing ghosts. Runs of four or more identical
/// sixels go out as `!N` RLE (N = total repeats, capped at 255 per `!`).
pub fn sixel_frame(grid: &[Vec<char>], cols: u16, rows: u16) -> Vec<u8> {
    let pixels = screenshot_pixels(grid); // 0 = dot on, row 0 = top
    let k = (((cols as usize) * 8 / PIX_W).min((rows as usize).saturating_sub(1) * 16 / PIX_H))
        .clamp(1, 6);
    let (w, h) = (PIX_W * k, PIX_H * k);
    let mut out = Vec::with_capacity(4096);
    out.extend_from_slice(b"\x1b[H\x1bPq#0;2;0;0;0#1;2;100;100;100");
    let bands = h.div_ceil(6);
    for b in 0..bands {
        out.extend_from_slice(b"#0");
        rle(&mut out, b'~', w); // black plane: every sixel fully lit
        out.push(b'$');
        out.extend_from_slice(b"#1");
        let mut x = 0;
        while x < w {
            let c = band_char(&pixels, b, x, k, h);
            let mut n = 1;
            while x + n < w && band_char(&pixels, b, x + n, k, h) == c {
                n += 1;
            }
            x += n;
            rle(&mut out, c, n);
        }
        if b + 1 < bands {
            out.push(b'-');
        }
    }
    out.extend_from_slice(b"\x1b\\");
    out
}

/// One sixel: column `x`, band `b`, the six pixels top (bit 0) to bottom,
/// set when the (upscaled) source pixel is on.
fn band_char(pixels: &[u8], b: usize, x: usize, k: usize, h: usize) -> u8 {
    let mut val = 0u8;
    for y in 0..6 {
        let py = b * 6 + y;
        if py < h && pixels[(py / k) * PIX_W + x / k] == 0 {
            val |= 1 << y;
        }
    }
    63 + val
}

/// `n` copies of sixel char `c`: `!N` RLE in chunks of 255 from four up,
/// literal below that (`!` and digits lie outside the sixel range).
fn rle(out: &mut Vec<u8>, c: u8, n: usize) {
    if n < 4 {
        for _ in 0..n {
            out.push(c);
        }
        return;
    }
    let mut left = n;
    while left > 0 {
        let m = left.min(255);
        out.extend_from_slice(format!("!{m}").as_bytes());
        out.push(c);
        left -= m;
    }
}

/// The Spectrum picture emitters (M6b): the headless `render_frame` RGB frame
/// (352x288 — the 256x192 screen inside its 48px border) out as real pixels,
/// the SAME picture the headless screenshot writes. Kitty gets its own
/// protocol (colour PNG file transfer, [`spectrum_kitty_frame`]); every other
/// terminal a colour sixel DCS ([`spectrum_sixel_frame`]). Both fit the
/// picture into `cols x rows` cells at the Spectrum's aspect, letterboxed:
/// kitty by the protocol's `c`/`r` placement scaling (the terminal keeps the
/// aspect), sixel by an integer upscale `k` that fills the cells — the spare
/// axis is the terminal's own background (the letterbox).
pub fn spectrum_kitty_frame(rgb: &[u8], w: u32, h: u32, cols: u16, rows: u16) -> Vec<u8> {
    let path = std::env::temp_dir().join(format!("i8080-sp-kitty-{}.png", std::process::id()));
    let png = crate::png_rgb(w, h, rgb);
    let tmp = path.with_extension("png.tmp");
    if std::fs::write(&tmp, &png)
        .and_then(|()| std::fs::rename(&tmp, &path))
        .is_err()
    {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(96);
    out.extend_from_slice(b"\x1b[H\x1b_Ga=T,i=1,q=2,f=100,t=f,s=");
    out.extend_from_slice(w.to_string().as_bytes());
    out.extend_from_slice(b",v=");
    out.extend_from_slice(h.to_string().as_bytes());
    out.extend_from_slice(format!(",c={},r={}", cols.max(1), rows.max(1)).as_bytes());
    out.extend_from_slice(b";");
    out.extend_from_slice(&base64(path.to_string_lossy().as_bytes()));
    out.extend_from_slice(b"\x1b\\");
    out
}

/// The whole picture as one colour sixel: home, `Pq`, a register per distinct
/// colour in the frame (register 0 is the black background, `#n;2;r;g;b` —
/// the VT3xx syntax), then per 6-row band the black plane (`#0` + a fully
/// lit run, so no frame ghosts the next) and one plane per colour register
/// (a column's sixel carries that register's pixels only, `?` where it has
/// none — runs of `?` go out as `!N` RLE, the picture's flat areas collapse).
/// Upscaled by `k` (letterbox fit into the cells, clamped 1..=6); bit 0 of a
/// sixel is its top pixel; `-` steps a band down, `$` returns to column 0.
pub fn spectrum_sixel_frame(rgb: &[u8], w: u32, h: u32, cols: u16, rows: u16) -> Vec<u8> {
    let (wo, ho) = (w as usize, h as usize);
    let k = (((cols.max(1)) as usize * 8 / wo).min((rows.max(1)) as usize * 16 / ho)).clamp(1, 6);
    let (w, h) = (wo * k, ho * k);
    // The registers: black first, then the distinct colours of the frame in
    // scan order (a Spectrum picture carries at most 16: ink/paper/border
    // normal and bright).
    let mut regs: Vec<(u8, u8, u8)> = vec![(0, 0, 0)];
    for i in (0..rgb.len()).step_by(3) {
        let c = (rgb[i], rgb[i + 1], rgb[i + 2]);
        if c != (0, 0, 0) && !regs.contains(&c) {
            regs.push(c);
            if regs.len() == 16 {
                break;
            }
        }
    }
    let px_at = |x: usize, py: usize| -> (u8, u8, u8) {
        let i = ((py / k) * wo + x / k) * 3;
        (rgb[i], rgb[i + 1], rgb[i + 2])
    };
    let mut out = Vec::with_capacity(4096);
    out.extend_from_slice(b"\x1b[H\x1bPq");
    for (n, (r, g, b)) in regs.iter().enumerate() {
        out.extend_from_slice(format!("#{n};2;{r};{g};{b}").as_bytes());
    }
    let bands = h.div_ceil(6);
    for b in 0..bands {
        // The black background plane.
        out.extend_from_slice(b"#0");
        rle(&mut out, b'~', w);
        out.push(b'$');
        // One plane per colour register.
        for (reg, _) in regs.iter().enumerate().skip(1) {
            out.extend_from_slice(format!("#{reg}").as_bytes());
            let mut x = 0;
            while x < w {
                let mut val = 0u8;
                for y in 0..6 {
                    let py = b * 6 + y;
                    if py < h && px_at(x, py) == regs[reg] {
                        val |= 1 << y;
                    }
                }
                let mut n = 1;
                while x + n < w {
                    let mut v2 = 0u8;
                    for y in 0..6 {
                        let py = b * 6 + y;
                        if py < h && px_at(x + n, py) == regs[reg] {
                            v2 |= 1 << y;
                        }
                    }
                    if v2 != val {
                        break;
                    }
                    n += 1;
                }
                x += n;
                rle(&mut out, if val == 0 { b'?' } else { 63 + val }, n);
            }
            out.push(b'$');
        }
        if b + 1 < bands {
            out.push(b'-');
        }
    }
    out.extend_from_slice(b"\x1b\\");
    out
}
