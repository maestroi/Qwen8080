//! M3a-2 — the EAR feed: a `.tap`'s blocks as the Sinclair tape waveform the
//! ROM's own loader reads through EAR (IN 0xFE bit 6). The pulse lengths are
//! the committed ROM's own: its SAVE routine (skoolkid 04C2) writes leader
//! pulses of 2168 T-states, a sync 'on' pulse of 735 T-states after a quiet
//! gap, and data bits as two pulses of 855 (reset) or 1710 (set) T-states
//! with no gaps, lowest byte first and MSB first inside each byte. These
//! tests pin that structure out of the feed's edge timeline, built from
//! synthetic taps (no fixture, no network). The leader length and the sync
//! gap are the two constants swept against the real loader (NOTES's M3a-2
//! handoff), so the tests pass them in explicitly.

use i8080_cli::tape_feed::{TapeFeed, BIT_RESET_PULSE, BIT_SET_PULSE, LEADER_PULSE, SYNC_ON};
use i8080_cli::tape_tap::TapReader;

/// Leader edges and sync gap used by the structure tests (small, arbitrary —
/// the real-loader values are swept at integration time).
const LEADER_EDGES: u64 = 5;
const SYNC_GAP: u64 = 1400;

/// A valid two-block tap: a header block (flag 0x00, 17 data bytes) and a
/// data block (flag 0xFF, one byte 0x00). Checksums are the XOR of flag and
/// data (GOAL's TAP layout, the ROM's LD_BYTES parity rule).
fn synthetic_tap() -> Vec<u8> {
    let mut out = Vec::new();
    // Header block: 17 bytes of header data (type 3 code, no autostart).
    let mut header = vec![3u8];
    header.extend_from_slice(b"TEST      ");
    header.extend_from_slice(&[2u8, 0]); // data length 2
    header.extend_from_slice(&[0x00, 0x80]); // param1 = 32768
    header.extend_from_slice(&[0x00, 0x80]); // param2
    let mut body = vec![0u8]; // flag: header
    body.extend_from_slice(&header);
    let chk = body.iter().fold(0u8, |a, &b| a ^ b);
    body.push(chk);
    out.extend_from_slice(&(body.len() as u16).to_le_bytes());
    out.extend_from_slice(&body);
    // Data block: flag 0xFF, one data byte 0x00, parity 0xFF.
    let mut body = vec![0xFFu8, 0x00];
    let chk = body.iter().fold(0u8, |a, &b| a ^ b);
    body.push(chk);
    out.extend_from_slice(&(body.len() as u16).to_le_bytes());
    out.extend_from_slice(&body);
    out
}

/// The edge timeline of the synthetic tap, as (T-state, level after the edge).
fn edges() -> Vec<(u64, bool)> {
    let feed = TapeFeed::new(&synthetic_tap(), 0, LEADER_EDGES, SYNC_GAP).unwrap();
    feed.edges().to_vec()
}

#[test]
fn leader_is_pulses_of_2168_tstates() {
    let e = edges();
    for (k, edge) in e.iter().take(LEADER_EDGES as usize).enumerate() {
        assert_eq!(edge.0, (k as u64) * LEADER_PULSE, "leader edge {k}");
    }
    // The first leader edge falls from the idle-high quiet; levels alternate.
    assert!(!e[0].1, "first leader edge is low");
    for w in e[..LEADER_EDGES as usize].windows(2) {
        assert_ne!(w[1].1, w[0].1, "leader polarity");
    }
}

#[test]
fn sync_on_pulse_follows_the_gap_then_the_first_data_bit() {
    let e = edges();
    // The sync's first edge: SYNC_GAP after the last leader edge, a real
    // transition (the ROM's LD_SYNC accepts the first edge in ~(956,3493] T).
    let last_leader = (LEADER_EDGES - 1) * LEADER_PULSE;
    let sync = e[LEADER_EDGES as usize];
    assert_eq!(sync.0, last_leader + SYNC_GAP, "sync starts after the gap");
    assert!(sync.1, "sync edge is a transition from the low leader");
    // The sync 'on' pulse runs 735 T before the first data bit's first edge.
    let first_bit = e[LEADER_EDGES as usize + 1];
    assert_eq!(first_bit.0 - sync.0, SYNC_ON, "sync 'on' pulse is 735 T");
    assert!(
        !first_bit.1,
        "the first data bit starts with its 'off' pulse"
    );
}

#[test]
fn data_bits_are_two_pulses_msb_first_with_parity_last() {
    // A one-block tap (flag 0xFF, data 0x00, parity 0xFF) so the bit trace
    // starts at the timeline head: eight set bits, eight reset, eight set.
    let mut tap = Vec::new();
    let mut body = vec![0xFFu8, 0x00];
    let chk = body.iter().fold(0u8, |a, &b| a ^ b);
    body.push(chk);
    tap.extend_from_slice(&(body.len() as u16).to_le_bytes());
    tap.extend_from_slice(&body);
    let feed = TapeFeed::new(&tap, 0, LEADER_EDGES, SYNC_GAP).unwrap();
    let e = feed.edges();
    let mut t = e[LEADER_EDGES as usize + 1].0; // first bit's start
    let mut idx = (LEADER_EDGES as usize) + 1;
    for &byte in &[0xFFu8, 0x00, 0xFF] {
        for bit in (0..8).rev() {
            let one = byte & (1 << bit) != 0;
            let width = if one { BIT_SET_PULSE } else { BIT_RESET_PULSE };
            assert_eq!(e[idx].0, t, "bit 'off' start at {t}");
            assert!(!e[idx].1);
            t += width;
            assert_eq!(e[idx + 1].0, t, "bit 'on' start at {t}");
            assert!(e[idx + 1].1);
            t += width;
            idx += 2;
        }
    }
    // The last block ends with ONE more real edge, one pulse width past the
    // last one (measured: the ROM measures the parity byte's last bit as its
    // pulse's start — the NEXT edge — and with no edge there the measurement
    // timed out). It flips the wire low, so the parity bit reads from its own
    // width.
    assert_eq!(idx + 1, e.len(), "one end edge after the parity byte");
    assert_eq!(e[idx].0, t, "end edge one pulse past the last one");
    assert!(!e[idx].1, "the end edge flips low");
    assert!(
        feed.sample(t - 1),
        "the last 'on' pulse is high before it ends"
    );
    assert!(
        !feed.sample(t - BIT_SET_PULSE - 1),
        "the last bit's 'off' pulse is low"
    );
}

#[test]
fn sample_tracks_the_edge_timeline_and_the_start_anchor() {
    let feed = TapeFeed::new(&synthetic_tap(), 1000, LEADER_EDGES, SYNC_GAP).unwrap();
    // Before the anchor: quiet (idle-high), no edges fed yet.
    assert!(feed.sample(999));
    // The first leader edge (pulse 0, the low one) flips at the anchor.
    assert!(!feed.sample(1000));
    assert!(!feed.sample(1000 + LEADER_PULSE - 1));
    assert!(feed.sample(1000 + LEADER_PULSE));
    // Every edge's level holds until the next edge.
    for &(t, level) in feed.edges() {
        assert_eq!(feed.sample(1000 + t), level, "level at edge {t}");
    }
}

#[test]
fn blocks_follow_each_other_back_to_back() {
    // A two-block tap: each block ends with its parity byte's last 'on'
    // pulse (high), so the next block's first leader edge is a real
    // transition and its leader restarts with 2168-T pulses at once.
    let feed = TapeFeed::new(&synthetic_tap(), 0, LEADER_EDGES, SYNC_GAP).unwrap();
    let e = feed.edges();
    // Block 1: 5 leader + 1 sync + 19 bytes x 16 bit edges = 310 edges.
    let block1_edges = 1 + LEADER_EDGES as usize + 19 * 16;
    // Block 2: 5 leader + 1 sync + 3 bytes x 16 bit edges + 1 end edge (the
    // last block's measured parity-bit end edge) = 55 edges.
    assert_eq!(e.len(), block1_edges + 55, "both blocks in the timeline");
    let restart = e[block1_edges];
    assert!(!restart.1, "the second block's first leader pulse is low");
    assert_eq!(e[block1_edges + 1].0 - restart.0, LEADER_PULSE);
    // And the parser agrees the tap has two blocks.
    assert_eq!(TapReader::new(&synthetic_tap()).count(), 2);
}
