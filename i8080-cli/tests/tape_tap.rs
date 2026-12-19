//! M3a-1 — the .tap parser as a tested library (GOAL "Facts about the
//! target", the TAP entry): blocks of a 2-byte little-endian length, then
//! the flag byte (0x00 header, 0xFF data), the data and the XOR checksum
//! over flag and data; a header's 17 bytes: type, 10-space-padded name,
//! data length, parameter 1 (autostart line, >= 32768 for none; a code
//! block's start address), parameter 2. The tests build synthetic taps in
//! code (no fixture, no network) and pin that layout through the public
//! API the EAR feed (M3a-2) consumes: a block iterator + header struct.

use i8080_cli::tape_tap::{parse_header, BlockFlag, TapBlock, TapError, TapReader};

/// Build one block exactly as GOAL's layout says: 2-byte LE length over
/// flag+data+checksum, the flag, the data, the XOR of flag and data.
fn block(flag: u8, data: &[u8]) -> Vec<u8> {
    let len = (data.len() + 2) as u16; // flag + data + checksum
    let mut b = Vec::new();
    b.extend_from_slice(&len.to_le_bytes());
    b.push(flag);
    b.extend_from_slice(data);
    let xor = data.iter().fold(flag, |acc, &x| acc ^ x);
    b.push(xor);
    b
}

/// A header block's 17 bytes, pinned to GOAL's field order.
fn header_bytes(kind: u8, name: &str, len: u16, p1: u16, p2: u16) -> Vec<u8> {
    assert!(name.len() <= 10);
    let mut d = Vec::new();
    d.push(kind);
    d.extend_from_slice(name.as_bytes());
    d.extend(std::iter::repeat_n(b' ', 10 - name.len())); // padded with spaces to 10
    d.extend_from_slice(&len.to_le_bytes());
    d.extend_from_slice(&p1.to_le_bytes());
    d.extend_from_slice(&p2.to_le_bytes());
    assert_eq!(d.len(), 17);
    d
}

#[test]
fn iterates_blocks_and_parses_a_program_header_and_data() {
    // A typical "LOAD """ tape: one program header, then the program data.
    let h = header_bytes(0, "LOAD", 6, 0, 32767);
    let code: Vec<u8> = vec![0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0xFF, 0x7F, 0x00];
    let mut tap = block(0x00, &h);
    tap.extend(block(0xFF, &code));

    let blocks: Vec<TapBlock> = TapReader::new(&tap)
        .collect::<Result<_, TapError>>()
        .unwrap();
    assert_eq!(blocks.len(), 2);
    assert_eq!(blocks[0].flag, BlockFlag::Header);
    assert_eq!(blocks[1].flag, BlockFlag::Data);
    assert_eq!(blocks[1].data, &code[..]);

    let hdr = parse_header(blocks[0].data).unwrap();
    // Pinned layout: type first, then the space-padded 10-byte name.
    assert_eq!(hdr.block_type, 0); // program
    assert_eq!(hdr.name, "LOAD"); // trailing padding trimmed
    assert_eq!(hdr.length, 6);
    assert_eq!(hdr.param1, 0);
    assert_eq!(hdr.param2, 32767);
    assert!(!hdr.autostart()); // param1 < 32768 → run at load
}

#[test]
fn autostart_none_is_param1_at_least_32768() {
    let h = header_bytes(3, "", 4, 32768, 0); // no autostart line
    let tap = block(0x00, &h);
    let blocks: Vec<TapBlock> = TapReader::new(&tap).collect::<Result<_, _>>().unwrap();
    let hdr = parse_header(blocks[0].data).unwrap();
    assert!(hdr.autostart()); // >= 32768 → no autostart
    assert_eq!(hdr.name, "");
}

#[test]
fn code_header_carries_the_start_address_as_param1() {
    // Type 3 (code), param1 = start address 0x8000 = 32768? No: 0x8000 is
    // 32768, so use 0x7FFF for an address and rely on the block kind.
    let h = header_bytes(3, "code", 2, 0x7FFF, 0);
    let tap = block(0x00, &h);
    let blocks: Vec<TapBlock> = TapReader::new(&tap).collect::<Result<_, _>>().unwrap();
    let hdr = parse_header(blocks[0].data).unwrap();
    assert_eq!(hdr.block_type, 3);
    assert_eq!(hdr.param1, 0x7FFF); // the code block's start address
    assert_eq!(hdr.param2, 0);
}

#[test]
fn wrong_checksum_is_rejected() {
    let h = header_bytes(0, "BAD", 1, 0, 0);
    let mut tap = block(0x00, &h);
    let last = tap.len() - 1;
    tap[last] ^= 0x01; // flip a checksum bit
    let err = TapReader::new(&tap).next().unwrap().unwrap_err();
    match err {
        TapError::BadChecksum { .. } => {}
        other => panic!("expected BadChecksum, got {other:?}"),
    }
}

#[test]
fn truncated_block_is_rejected() {
    let h = header_bytes(0, "TRUNC", 1, 0, 0);
    let mut tap = block(0x00, &h);
    tap.pop(); // drop the checksum
    let err = TapReader::new(&tap).next().unwrap().unwrap_err();
    match err {
        TapError::Truncated { .. } => {}
        other => panic!("expected Truncated, got {other:?}"),
    }
}

#[test]
fn data_block_body_is_verbatim_and_xor_covers_flag_plus_data() {
    // A data block whose body includes bytes that would break a naive
    // length-only framing: 0x00 flag inside the data itself.
    let body = vec![0xFF, 0x00, 0x55, 0x00, 0xAA];
    let tap = block(0xFF, &body);
    let blocks: Vec<TapBlock> = TapReader::new(&tap).collect::<Result<_, _>>().unwrap();
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].flag, BlockFlag::Data);
    assert_eq!(blocks[0].data, body);
    // The checksum really is the XOR of flag and every data byte:
    // 0xFF ^ 0xFF ^ 0x00 ^ 0x55 ^ 0x00 ^ 0xAA = 0xFF.
    assert_eq!(tap[tap.len() - 1], body.iter().fold(0xFFu8, |a, &x| a ^ x));
}

#[test]
fn trailing_garbage_and_empty_input() {
    let blocks: Vec<TapBlock> = TapReader::new(&[]).collect::<Result<_, _>>().unwrap();
    assert!(blocks.is_empty());
    // A stray byte after complete blocks is a truncation, not a block.
    let mut tap = block(0x00, &header_bytes(0, "X", 0, 0, 0));
    tap.push(0x42);
    let err = TapReader::new(&tap).last().unwrap().unwrap_err();
    match err {
        TapError::Truncated { .. } => {}
        other => panic!("expected Truncated for stray byte, got {other:?}"),
    }
}
