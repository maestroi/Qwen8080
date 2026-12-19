//! M3a-2k — the feed's post-tape EAR level and the z80doc `.incheck` gate:
//! the measurement edge may leave the wire HIGH (z80doc code pair,
//! leader_edges2=1532 even); the feed drops it one pulse later to the quiet
//! level so the post-tape IN(0xFE) reads the gate's 0xBF. (The CLI-quiet
//! variant fired mid-decode — pc 0x05F5 at retire — tape error 10:2.)
use i8080_cli::tape_feed::{TapeFeed, BIT_RESET_PULSE, LEADER_PULSE};

fn one_block_tap() -> Vec<u8> {
    let mut tap = Vec::new();
    let mut body = vec![0xFFu8, 0x00];
    let chk = body.iter().fold(0u8, |a, &b| a ^ b);
    body.push(chk);
    tap.extend_from_slice(&(body.len() as u16).to_le_bytes());
    tap.extend_from_slice(&body);
    tap
}

const LEADER_EDGES_EVEN: u64 = 6;

#[test]
fn high_measurement_edge_is_followed_by_a_quiet_low_edge() {
    let feed = TapeFeed::new(&one_block_tap(), 0, LEADER_EDGES_EVEN, 1400).unwrap();
    let end = feed.end_time();
    assert!(!feed.sample(end), "at the feed's end the wire is quiet-low");
    assert!(!feed.sample(end + 10 * LEADER_PULSE), "past the end");
    let e = feed.edges();
    let last = e.len() - 1;
    assert!(!e[last].1, "the last edge is the quiet-low one");
    assert!(e[last - 1].1, "the measurement edge flips the wire high");
    assert_eq!(e[last].0 - e[last - 1].0, BIT_RESET_PULSE, "one pulse past");
}

#[test]
fn low_measurement_edge_needs_no_quiet_edge() {
    let feed = TapeFeed::new(&one_block_tap(), 0, 5, 1400).unwrap();
    let e = feed.edges();
    let last = e.len() - 1;
    assert!(!e[last].1, "the measurement edge flips the wire low");
    assert!(
        !feed.sample(e[last].0 + 10 * LEADER_PULSE),
        "the tail is low"
    );
}
