//! M6b: the Spectrum pixel emitters — one RGB frame (352x288 with border)
//! out as the kitty graphics protocol (file transfer) and as a colour sixel
//! DCS stream. Expected shapes come from the protocols themselves (kitty's
//! APC `File=` control, the VT3xx sixel `#n;2;r;g;b` colour registers), and
//! the colours from GOAL's Spectrum palette (215/255 convention).

use i8080_cli::graphics;

/// A tiny RGB frame: red (215,0,0) everywhere except the last column,
/// which is white (215,215,215) — two palette colours, no guessing.
fn sample(w: u32, h: u32) -> Vec<u8> {
    let mut px = vec![0u8; (w * h * 3) as usize];
    for y in 0..h {
        for x in 0..w {
            let (r, g, b) = if x == w - 1 {
                (215, 215, 215)
            } else {
                (215, 0, 0)
            };
            let i = ((y * w + x) * 3) as usize;
            px[i] = r;
            px[i + 1] = g;
            px[i + 2] = b;
        }
    }
    px
}

#[test]
fn kitty_frame_is_an_apc_file_transfer_of_the_png() {
    let (w, h) = (8u32, 6u32);
    let out = graphics::spectrum_kitty_frame(&sample(w, h), w, h, 80, 24);
    let s = String::from_utf8_lossy(&out);
    // The APC control (an optional leading home is ours), the file-transfer
    // action, PNG format, temp-file path.
    assert!(
        out.starts_with(b"\x1b_G") || out.starts_with(b"\x1b[H\x1b_G"),
        "no APC start: {:?}",
        &out[..8.min(out.len())]
    );
    assert!(out.ends_with(b"\x1b\\"), "no ST");
    assert!(s.contains("a=T"), "not a transmit: {s}");
    assert!(s.contains("f=100"), "not PNG format: {s}");
    assert!(s.contains("t=f"), "not a file transfer: {s}");
    // The payload after ';' is base64 of the path; the file it names must
    // exist and be a PNG of exactly the frame's size (PNG spec: magic, then
    // IHDR with the big-endian dimensions at bytes 16..24).
    let payload = s.split(';').nth(1).unwrap();
    let payload = payload
        .strip_suffix("\u{1b}\\")
        .expect("payload ends with ST");
    let path = base64_decode(payload);
    let png = std::fs::read(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
    assert_eq!(&png[0..8], b"\x89PNG\r\n\x1a\n", "not a PNG");
    assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), w);
    assert_eq!(u32::from_be_bytes(png[20..24].try_into().unwrap()), h);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn sixel_frame_is_a_colour_dcs_with_palette_registers() {
    let (w, h) = (8u32, 6u32);
    let out = graphics::spectrum_sixel_frame(&sample(w, h), w, h, 80, 24);
    let s = String::from_utf8_lossy(&out);
    assert!(
        out.starts_with(b"\x1b[H\x1bPq"),
        "not a home + DCS q: {:?}",
        &out[..12.min(out.len())]
    );
    assert!(out.ends_with(b"\x1b\\"), "no ST");
    // VT3xx sixel colour syntax: #n;2;r;g;b. Both palette colours must be
    // carried as registers (red 215;0;0 and white 215;215;215).
    assert!(s.contains(";2;215;0;0"), "no red register: {s}");
    assert!(s.contains(";2;215;215;215"), "no white register: {s}");
    // One band of 6 rows: the sixel data must hold at least one column's
    // worth of pixels for the red region (any sixel char in range).
    assert!(out.iter().any(|c| (63..=126).contains(c)), "no sixel data");
}

fn base64_decode(s: &str) -> String {
    // std has no base64; decode by hand the way graphics.rs encodes.
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut acc = 0u32;
    let mut n = 0;
    let mut out = Vec::new();
    for c in s.bytes() {
        if c == b'=' {
            break;
        }
        let v = T.iter().position(|&t| t == c).expect("base64 char");
        acc = (acc << 6) | v as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((acc >> n) as u8);
        }
    }
    String::from_utf8(out).expect("utf-8 path")
}
