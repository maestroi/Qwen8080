//! `play --graphics`: the picture as real pixels instead of braille — the
//! kitty APC protocol on kitty (TERM), sixel elsewhere. Pinned at the byte
//! level (envelopes, chunking, no braille) plus pty drives of the shipped
//! binary on both protocols.

use i8080_cli::graphics::{kitty_frame, sixel_frame};
use i8080_cli::{GRID_COLS, GRID_ROWS};

fn blank() -> Vec<Vec<char>> {
    vec![vec!['\u{2800}'; GRID_COLS]; GRID_ROWS]
}

#[test]
fn sixel_frame_is_a_dcs_envelope_with_no_braille() {
    let frame = sixel_frame(&blank(), 80, 24);
    let text = String::from_utf8_lossy(&frame);
    assert!(text.starts_with("\x1b[H\x1bPq"), "DCS envelope: {text:?}");
    assert!(text.ends_with("\x1b\\"), "string terminator: {text:?}");
    assert!(
        text.contains("#0;2;0;0;0#1;2;100;100;100"),
        "color registers"
    );
    assert!(
        !text.contains('\u{2800}'),
        "the graphics path emits no braille characters"
    );
    // A blank picture at 80x24 upscales by 1: 256 rows = 43 bands = 42 '-'
    // separators; the white plane is all '?' (value 0), collapsed by RLE.
    assert_eq!(
        frame.iter().filter(|&&b| b == b'-').count(),
        42,
        "one separator per six-row band"
    );
}

#[test]
fn one_top_left_dot_encodes_as_the_top_bit_of_band_zero() {
    // Bit 0 of the cell is the top-left pixel (the renderer's dot 1): the
    // first column's first band gets bit 0 set — sixel '?' + 1 = '@' — and
    // bit 0 is the top pixel, so the mark sits at the top of the picture.
    let mut grid = blank();
    grid[0][0] = char::from_u32(0x2801).unwrap();
    let frame = sixel_frame(&grid, 80, 24);
    let text = String::from_utf8_lossy(&frame);
    let head = text.find('#').unwrap(); // past the color registers
    assert!(
        text[head..].contains('@'),
        "a lit top-left pixel must encode as '@' (bit 0): {text:?}"
    );
}

#[test]
fn kitty_frame_is_a_file_transfer_apc_whose_path_holds_the_png() {
    // icat's proven control — a=T,q=2,f=100,t=f with s/v — and the payload is
    // just the base64 of a path; the file at that path is the frame's PNG.
    let frame = kitty_frame(&blank(), 80, 24);
    let text = String::from_utf8_lossy(&frame);
    assert!(text.starts_with("\x1b_G"), "APC envelope: {text:?}");
    assert!(
        text.contains("a=T,q=2,f=100,t=f,s=224,v=256,c=80,r=23;"),
        "icat's control plus the letterbox: {text:?}"
    );
    assert!(text.ends_with("\x1b\\"), "APC terminator: {text:?}");
    assert!(
        !text.contains('\u{2800}'),
        "the graphics path emits no braille characters"
    );
    let semi = text.find(';').unwrap();
    let path = String::from_utf8_lossy(&decode_base64(text[semi + 1..text.len() - 2].as_bytes()))
        .to_string();
    let got = std::fs::read(&path).expect("the frame file must exist");
    let want = i8080_cli::png_grayscale(
        GRID_COLS as u32 * 2,
        GRID_ROWS as u32 * 4,
        &i8080_cli::screenshot_pixels(&blank()),
    );
    assert_eq!(got, want, "the transferred file is the frame PNG");
}

/// Reference base64 decoder for the round-trip test (independent of the
/// encoder under test).
fn decode_base64(data: &[u8]) -> Vec<u8> {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::new();
    let mut acc = 0u32;
    let mut bits = 0;
    for &c in data {
        if c == b'=' {
            break;
        }
        let v = T.iter().position(|&t| t == c).expect("base64 char");
        acc = (acc << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    out
}

/// One pty drive of `play --graphics` with `env` prefixed to the command;
/// returns the capture text.
fn drive(env: &str, want: &str) -> String {
    if std::process::Command::new("python3")
        .arg("--version")
        .output()
        .is_err()
    {
        eprintln!("python3 not available — skipping the pty drive");
        return String::new();
    }
    let rom = std::path::Path::new("../games/invaders.bin");
    assert!(rom.exists(), "games/invaders.bin must be built (M9)");
    let cap = format!(
        "/tmp/opencode/graphics-e2e-{want}-{}.txt",
        std::process::id()
    );
    let mut child = std::process::Command::new("python3")
        .args([
            "../checks/pty_drive.py",
            &cap,
            "20",
            "--",
            "sh",
            "-c",
            &format!(
                "stty rows 24 cols 80 2>/dev/null; {env} exec {} play --graphics {}",
                env!("CARGO_BIN_EXE_i8080"),
                rom.display()
            ),
        ])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("python3 checks/pty_drive.py must run");
    use std::io::Write;
    // Let frames draw, then Esc back to the list and q out. The \x escape
    // stays literal text: pty_drive.py decodes it.
    child
        .stdin
        .as_mut()
        .expect("piped stdin")
        .write_all(b"sleep 2.5\nsend \\x1b\nsleep 1.0\nsend q\nsleep 0.5\n")
        .expect("write the drive actions");
    drop(child.stdin.take());
    let status = child.wait().expect("wait for pty_drive");
    assert!(status.success(), "the pty session must end clean: {status}");
    let data = std::fs::read(&cap).expect("the capture must exist");
    let text = String::from_utf8_lossy(&data).to_string();
    assert!(
        !text.contains('\u{2800}'),
        "no braille on the graphics path"
    );
    assert!(text.contains("SCORE"), "the status line must still draw");
    text
}

#[test]
fn play_graphics_is_sixel_by_default_in_a_pty() {
    let text = drive("", "\x1bPq");
    assert!(text.contains("\x1bPq"), "sixel mode was never entered");
    assert!(text.contains("\x1b\\"), "sixel mode was never left");
}

#[test]
fn play_graphics_is_the_kitty_protocol_under_term_kitty() {
    let text = drive("TERM=xterm-kitty", "\x1b_G");
    assert!(text.contains("\x1b_G"), "the APC envelope never went out");
    assert!(
        text.contains("a=T,q=2,f=100,t=f"),
        "the file-transfer placement never went out"
    );
}
