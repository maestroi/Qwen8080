//! M3 — a corrupted block must reach the ROM's loader raw. The EAR feed frames
//! blocks by their 2-byte length and puts the tape's bytes on the wire verbatim
//! — flag, data, and the XOR parity byte exactly as they lie in the file — so a
//! block whose checksum does not match its data is decoded by the ROM's own
//! loader, which reports `R Tape loading error`, instead of being rejected here
//! at parse time (the CLI used to exit before the machine ever ran). TapReader's
//! validation stays for header parsing (tape_tap.rs `wrong_checksum_is_rejected`
//! pins it); the feed simply does not route through it.
//!
//! Red-first: on HEAD `TapeFeed::new_blocks` propagates TapReader's
//! `BadChecksum`, so a corrupt-checksum tape returns Err and the machine never
//! sees it.

use i8080_cli::tape_feed::{BlockSpec, TapeFeed};

/// A two-block tap whose SECOND block's parity byte is wrong: the data is fine
/// (flag 0xFF, one byte 0x00) but the checksum byte is 0x00 instead of the XOR
/// 0xFF. The ROM's LD_BYTES recomputes parity and must observe the mismatch.
fn corrupt_checksum_tap() -> Vec<u8> {
    let mut out = Vec::new();
    // Block 1: a valid header block (flag 0x00, 17 data bytes).
    let mut body = vec![0u8];
    body.push(3u8); // type 3 (code)
    body.extend_from_slice(b"TEST      ");
    body.extend_from_slice(&[2u8, 0]); // data length 2
    body.extend_from_slice(&[0x00, 0x80]); // param1 = 32768 (no autostart)
    body.extend_from_slice(&[0x00, 0x80]); // param2
    let chk = body.iter().fold(0u8, |a, &b| a ^ b);
    body.push(chk);
    out.extend_from_slice(&(body.len() as u16).to_le_bytes());
    out.extend_from_slice(&body);
    // Block 2: a data block (flag 0xFF, data 0x00) with a WRONG parity byte.
    let mut body = vec![0xFFu8, 0x00];
    body.push(0x00); // wrong parity (the XOR of flag+data is 0xFF)
    out.extend_from_slice(&(body.len() as u16).to_le_bytes());
    out.extend_from_slice(&body);
    out
}

#[test]
fn corrupt_checksum_block_is_fed_raw_not_rejected() {
    let tap = corrupt_checksum_tap();
    let spec = BlockSpec {
        leader_edges: 5,
        sync_gap: 1400,
    };
    // The feed must accept the corrupt tape and build its waveform, framing the
    // blocks raw so the ROM's loader sees the wrong parity byte. (On HEAD this
    // is Err(BadChecksum) — the tape is rejected before the machine runs.)
    let feed = TapeFeed::new_blocks(&tap, 0, std::slice::from_ref(&spec), 0)
        .expect("a corrupt-checksum tape must be fed raw, not rejected");
    // Both blocks are framed: 2 leaders+sync+bits each. The corrupt block's
    // bytes are on the wire (its bit pattern differs from a corrected one).
    assert!(!feed.edges().is_empty(), "the feed built a waveform");
    assert!(feed.end_time() > 0, "the waveform has a length");
}

#[test]
fn corrupt_parity_byte_reaches_the_wire_verbatim() {
    // The wrong parity byte (0x00) must be what the feed encodes, not a
    // recomputed 0xFF: decode the last block's final byte back out of the edge
    // timeline. Each bit is two pulses of 855 (0) or 1710 (1) T-states, so the
    // byte's bits are read off the pulse widths.
    let tap = corrupt_checksum_tap();
    let spec = BlockSpec {
        leader_edges: 5,
        sync_gap: 1400,
    };
    let feed = TapeFeed::new_blocks(&tap, 0, std::slice::from_ref(&spec), 0).unwrap();
    let e = feed.edges();
    // The last block starts after block 1's edges. Block 1 = 5 leader + 1 sync
    // + 19 bytes * 16 edges = 310 edges. The last block's bytes start at its
    // sync + 1: find the final byte's 16 edges by walking from block 2's head.
    let block2_head = 1 + 5 + 19 * 16; // block 1's edge count
                                       // Block 2: 5 leader + 1 sync, then bytes (flag, data, parity) 16 edges each.
    let mut idx = block2_head + 5 + 1;
    let mut last_byte: u8 = 0;
    for _byte in 0..3 {
        last_byte = 0;
        for _bit in (0..8).rev() {
            // 'off' pulse then 'on' pulse; width decides the bit.
            let off_t = e[idx].0;
            let on_t = e[idx + 1].0;
            let width = on_t - off_t;
            let one = width > 1000; // 1710 (set) vs 855 (reset)
            last_byte = (last_byte << 1) | u8::from(one);
            idx += 2;
        }
    }
    // The wire carries the file's wrong parity byte 0x00, not a corrected 0xFF.
    assert_eq!(last_byte, 0x00, "the wrong parity byte is fed verbatim");
}
