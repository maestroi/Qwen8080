//! M3a-2 — the EAR feed: a `.tap`'s blocks as the Sinclair tape waveform the
//! ROM's own loader reads through EAR (IN 0xFE bit 6), fed as fast as the host
//! can (GOAL's non-goals: no real tape speed, no border stripes).
//!
//! The pulse lengths are the committed ROM's own, not ours: its SAVE routine
//! (skoolkid 04C2, SA_LEADER/SA_SYNC_1/SA_SYNC_2/SA_BIT_1/SA_BIT_2) writes
//! leader pulses of 2168 T-states, a sync of a 667-T 'off' then a 735-T 'on',
//! and data bits as two pulses of 855 (reset) or 1710 (set) T-states with no
//! gaps between sync and the first flag bit nor between bytes — and its LOAD
//! (skoolkid 0556/05E3, LD_BYTES/LD_EDGE_1/LD_EDGE_2) decodes exactly that:
//! LD_EDGE counts passes of 58 T-states into B without resetting it (the
//! caller's constant is the base; timeout when B wraps to 0), the leader pair
//! must land with B > $C6, LD_SYNC accepts the first edge with B < $D4
//! (<≈1045 T after the count end; retries while B ≥ $D4, up to ≈3548 T), and
//! a bit reads 1 when B > $CB.
//!
//! The leader is the ROM's 256 counted edge pairs after its confirm edge
//! (NOTES's M3a-2 handoff: pair-256's 2nd edge lands at confirm + 256×4336,
//! so the sync starts 956–3493 T after it — `SYNC_GAP`, swept against the real
//! loader until z80doc decodes). `LEADER_EDGES` is the leader's edge count
//! from the feed anchor to the sync; the anchor and the gap are the two swept
//! constants.

use crate::tape_tap::{TapError, TapReader};

/// One leader pulse (the ROM's SA_LEADER: 2168 T-states per MIC edge).
pub const LEADER_PULSE: u64 = 2168;
/// Leader edges from the feed anchor to the sync (anchor + confirm + 256
/// counted pairs); swept against the real loader (NOTES's handoff).
pub const LEADER_EDGES: u64 = 1513;
/// Quiet gap from the last leader edge to the sync's first edge; the ROM's
/// LD_SYNC window is ≈(956, 3493] T (handoff), swept ±few hundred T.
pub const SYNC_GAP: u64 = 1400;
/// The sync's 'on' pulse (SA_SYNC_2: 735 T-states from OUT to OUT).
pub const SYNC_ON: u64 = 735;
/// A reset bit's pulses (SA_BIT: two of 855 T-states).
pub const BIT_RESET_PULSE: u64 = 855;
/// A set bit's pulses (SA_BIT: two of 1710 T-states).
pub const BIT_SET_PULSE: u64 = 1710;

/// One block's leader length and sync gap. The ROM's LD_WAIT burns a B-register
/// dependent number of leader edges before its 256 counted pairs, and the
/// leftover B differs per block (each LD_BYTES re-enter with the previous
/// block's decode leftover), so every block's sync needs its own (leader, gap):
/// swept against the real loader. Blocks past the end of a specs slice reuse
/// its last spec.
#[derive(Debug, Clone, Copy)]
pub struct BlockSpec {
    /// Leader edges from this block's first edge to its sync.
    pub leader_edges: u64,
    /// Quiet gap from the last leader edge to the sync's first edge: it must
    /// land inside LD_SYNC's close-edge window (B < $D4, <≈1045 T after the
    /// 256-pair count end) — or up to ≈3548 T out, where LD_SYNC retries once
    /// and the retry accepts it (measured: blk1 at 2728 T out, retry accepts
    /// at 535 T — tests/sp_tape_decode.rs).
    pub sync_gap: u64,
}

/// Split a tap's bytes after its first `n` blocks, for the per-LOAD feeds: the
/// boot `LOAD ""` reads the first block pair (the BASIC program), the program's
/// `LOAD "" CODE` the next pair (the code block), each fed as its own waveform
/// so the ROM's loader phase-locks onto each block's first leader edge.
pub fn split_tap(tap: &[u8], n: usize) -> Result<(Vec<u8>, Vec<u8>), TapError> {
    let mut off = 0usize;
    for _ in 0..n {
        if tap.len() - off < 2 {
            return Err(TapError::Truncated {
                offset: off,
                need: 2,
            });
        }
        let ln = u16::from_le_bytes([tap[off], tap[off + 1]]) as usize;
        let start = off;
        off += 2 + ln;
        if off > tap.len() {
            return Err(TapError::Truncated {
                offset: start,
                need: ln + 2,
            });
        }
    }
    Ok((tap[..off].to_vec(), tap[off..].to_vec()))
}

/// The tape waveform: an edge timeline (T-state, EAR level after the edge) over
/// the tap's blocks, anchored at a machine T-state (`start`). The ROM's loader
/// sees it through `SpectrumBus::set_ear` (IN 0xFE bit 6).
pub struct TapeFeed {
    /// (timeline T-state, EAR level after the edge), ascending.
    edges: Vec<(u64, bool)>,
    /// Machine T-state at which timeline 0 begins.
    start: u64,
    /// Monotonic sampling cursor (the machine samples with rising t).
    cursor: usize,
    /// Level in effect before the first edge (the quiet tape's idle-high EAR).
    idle: bool,
}

impl TapeFeed {
    /// The waveform of `tap`'s blocks with every block given the same leader
    /// length and sync gap, blocks back-to-back (no hold).
    pub fn new(
        tap: &[u8],
        start: u64,
        leader_edges: u64,
        sync_gap: u64,
    ) -> Result<TapeFeed, TapError> {
        let spec = BlockSpec {
            leader_edges,
            sync_gap,
        };
        TapeFeed::new_blocks(tap, start, std::slice::from_ref(&spec), 0)
    }

    /// The waveform with one [`BlockSpec`] per block (extra blocks reuse the
    /// last) and `block_hold` T-states of idle-high quiet held after each
    /// block's last bit, before the next block's first leader edge. The hold
    /// gives the ROM's per-block LD_BYTES re-entry (its `IN A,($FE)` at 0562
    /// re-reads EAR) a clean idle-high to lock onto, so every block's loader
    /// sees the same first-edge timing.
    pub fn new_blocks(
        tap: &[u8],
        start: u64,
        specs: &[BlockSpec],
        block_hold: u64,
    ) -> Result<TapeFeed, TapError> {
        let mut edges = Vec::new();
        let mut t = 0u64;
        let mut level = true; // the quiet tape idles high
                              // Frame the blocks raw (no checksum/flag validation): the feed puts the
                              // tape's bytes on the wire verbatim — flag, data and the file's own XOR
                              // parity byte — so a corrupted block is decoded by the ROM's loader,
                              // which reports its own `R Tape loading error`, instead of being
                              // rejected here before the machine runs (tests/sp_tape_corrupt.rs).
        let mut reader = TapReader::new(tap);
        let mut bodies: Vec<&[u8]> = Vec::new();
        while let Some(raw) = reader.next_raw() {
            bodies.push(raw?);
        }
        let nblocks = bodies.len();
        for (i, &body) in bodies.iter().enumerate() {
            let spec = specs[i.min(specs.len() - 1)];
            // The leader: `spec.leader_edges` pulses of 2168 T-states,
            // alternating levels; pulse 0 is the low one (the first edge after
            // the quiet falls the level — the ROM's LD_START anchors on it).
            if i > 0 {
                // The hold: idle-high quiet since the block's last 'on' pulse.
                t += block_hold;
            }
            for k in 0..spec.leader_edges {
                level = if k == 0 { false } else { !level };
                edges.push((t, level));
                t += LEADER_PULSE;
            }
            // The sync: `spec.sync_gap` of quiet after the last leader edge,
            // then the 'on' pulse (735 T); LD_SYNC accepts the sync's first
            // edge (B < $D4) as the marker, then 059B consumes the pulse's
            // finishing edge — here the first data bit's first pulse's start.
            // The loop left t one pulse past the last edge; step back to it.
            t = t - LEADER_PULSE + spec.sync_gap;
            level = !level;
            edges.push((t, level));
            t += SYNC_ON;
            // The bytes: flag, data, parity — MSB first, each bit two pulses
            // of 855 (0) or 1710 (1) T-states, no gaps (SA_BIT: "no gaps
            // either between the sync pulse and the first bit of the flag, or
            // between bytes"). The pulses ALTERNATE from the sync edge's level
            // — every pushed edge must be a real transition: an even leader
            // count leaves the wire high, the sync edge low, and a forced-low
            // first pulse would be a phantom edge the ROM never sees, so its
            // 059B 'on-pulse finishing edge' lands a whole pulse late and the
            // flag byte misreads (measured: tests/sp_tape_decode.rs — blk1's
            // FF flag decoded FE → LD_FLAG mismatch → tape error). Odd leader
            // counts (the swept 1513) end low, so this is the classic
            // off-then-on bit shape for them, unchanged.
            for &byte in body {
                for bit in (0..8).rev() {
                    let width = if byte & (1 << bit) != 0 {
                        BIT_SET_PULSE
                    } else {
                        BIT_RESET_PULSE
                    };
                    level = !level;
                    edges.push((t, level));
                    t += width;
                    level = !level;
                    edges.push((t, level));
                    t += width;
                }
            }
            // The tape's end: the ROM measures the parity byte's last bit as
            // (its pulse's start, the NEXT edge) — for every block but the
            // last, that edge is the next block's first leader edge (the
            // hold's 700 T lands inside the bit's window); for the last block
            // the tape would simply end and the measurement times out (measured:
            // tests/sp_tape_decode.rs — blk1's parity byte never decoded). One
            // more real edge, one pulse-width past the last one (t already
            // carries the last bit's width), so the bit reads from its own
            // width: 0→189, 1→223, clean around the $CB threshold.
            if i == nblocks - 1 {
                level = !level;
                edges.push((t, level));
                // M3a-2k: if the measurement edge left the wire HIGH, drop
                // it one pulse later to the quiet level (bit 6 = 0) so a
                // post-tape IN(0xFE) reads the z80doc gate's 0xBF without
                // any mid-decode quiet (the CLI-quiet variant fired while
                // the ROM was still decoding — pc 0x05F5 at retire — and
                // gave `R Tape loading error, 10:2`). The edge is one pulse
                // PAST the measurement edge, so the ROM's last-bit decode
                // (its 05F5 loop) never sees a mid-decode flip.
                if level {
                    level = false;
                    edges.push((t + BIT_RESET_PULSE, level));
                }
            }
        }
        Ok(TapeFeed {
            edges,
            start,
            cursor: 0,
            idle: true,
        })
    }

    /// The edge timeline (timeline T-states), for tests.
    pub fn edges(&self) -> &[(u64, bool)] {
        &self.edges
    }

    /// The timeline T-state of the last edge (the waveform's end); the machine
    /// T-state `start + end_time` is when the tape runs out.
    pub fn end_time(&self) -> u64 {
        self.edges.last().map_or(0, |&(t, _)| t)
    }

    /// The EAR level at machine T-state `t` (binary search — the machine
    /// drives `ear_at`, which advances the cursor instead).
    pub fn sample(&self, t: u64) -> bool {
        if t < self.start {
            return self.idle;
        }
        let t = t - self.start;
        match self.edges.binary_search_by(|&(et, _)| et.cmp(&t)) {
            Ok(i) => self.edges[i].1,
            Err(0) => self.idle,
            Err(i) => self.edges[i - 1].1,
        }
    }

    /// The EAR level at machine T-state `t`, advancing the cursor (the
    /// machine samples once per step with rising t — O(1) amortised).
    pub fn ear_at(&mut self, t: u64) -> bool {
        if t < self.start {
            return true;
        }
        let t = t - self.start;
        while self.cursor < self.edges.len() && self.edges[self.cursor].0 <= t {
            self.idle = self.edges[self.cursor].1;
            self.cursor += 1;
        }
        self.idle
    }
}
