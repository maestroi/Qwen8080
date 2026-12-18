//! M3a-1 — the `.tap` parser as a tested library (GOAL "Facts about the
//! target": the TAP format). A tape is a sequence of blocks: a 2-byte
//! little-endian length, the flag byte (0x00 header, 0xFF data), the data
//! and a 1-byte checksum, the XOR of all bytes including the flag. A
//! header's data is 17 bytes: type, a 10-character name padded with
//! spaces, the data length, parameter 1 (the autostart line, >= 32768 for
//! none; a code block's start address) and parameter 2.
//!
//! The EAR feed (M3a-2) consumes this as a block iterator: pull `Block`
//! values off a `TapReader` over the file bytes; header blocks parse with
//! `parse_header`. Nothing here touches the machine — pure parsing.

use std::fmt;

/// The flag byte of a block (GOAL: 0x00 header, 0xFF data).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockFlag {
    Header,
    Data,
}

impl BlockFlag {
    /// The raw flag byte.
    pub fn byte(self) -> u8 {
        match self {
            BlockFlag::Header => 0x00,
            BlockFlag::Data => 0xFF,
        }
    }
}

/// One block: its flag and the data after the flag, checksum stripped.
#[derive(Debug, Clone, Copy)]
pub struct TapBlock<'a> {
    pub flag: BlockFlag,
    pub data: &'a [u8],
}

/// A parsed 17-byte header block (field order pinned by GOAL).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TapHeader {
    /// 0 program, 1 number array, 2 character array, 3 code.
    pub block_type: u8,
    /// The 10-byte name with its trailing space padding trimmed.
    pub name: String,
    /// Length of the following data block.
    pub length: u16,
    /// Autostart line (>= 32768 for none) or a code block's start address.
    pub param1: u16,
    /// Parameter 2 (unused by the ROM's loader for these types).
    pub param2: u16,
}

impl TapHeader {
    /// True when there is no autostart line: parameter 1 is >= 32768.
    pub fn autostart(&self) -> bool {
        self.param1 >= 32768
    }
}

/// Why a tape could not be parsed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TapError {
    /// The bytes end mid-block (or a stray byte follows the last block).
    Truncated { offset: usize, need: usize },
    /// The block's checksum is not the XOR of flag and data.
    BadChecksum {
        offset: usize,
        expected: u8,
        got: u8,
    },
    /// An unknown flag byte (not 0x00 header / 0xFF data).
    BadFlag { offset: usize, flag: u8 },
    /// A header block whose data is not 17 bytes.
    ShortHeader { len: usize },
}

impl fmt::Display for TapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TapError::Truncated { offset, need } => {
                write!(f, "truncated at offset {offset}: need {need} more bytes")
            }
            TapError::BadChecksum {
                offset,
                expected,
                got,
            } => {
                write!(
                    f,
                    "bad checksum at offset {offset}: want {expected:#04x}, got {got:#04x}"
                )
            }
            TapError::BadFlag { offset, flag } => {
                write!(f, "bad flag {flag:#04x} at offset {offset}")
            }
            TapError::ShortHeader { len } => write!(f, "header data is {len} bytes, want 17"),
        }
    }
}

impl std::error::Error for TapError {}

/// Parse a header block's 17 data bytes (GOAL's field order).
pub fn parse_header(data: &[u8]) -> Result<TapHeader, TapError> {
    if data.len() != 17 {
        return Err(TapError::ShortHeader { len: data.len() });
    }
    let name_bytes = &data[1..11];
    let end = name_bytes
        .iter()
        .rposition(|&b| b != b' ')
        .map_or(0, |p| p + 1);
    Ok(TapHeader {
        block_type: data[0],
        name: String::from_utf8_lossy(&name_bytes[..end]).into_owned(),
        length: u16::from_le_bytes([data[11], data[12]]),
        param1: u16::from_le_bytes([data[13], data[14]]),
        param2: u16::from_le_bytes([data[15], data[16]]),
    })
}

/// Iterator over the blocks of a tape's bytes.
pub struct TapReader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> TapReader<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        TapReader { bytes, pos: 0 }
    }
}

impl<'a> Iterator for TapReader<'a> {
    type Item = Result<TapBlock<'a>, TapError>;

    fn next(&mut self) -> Option<Self::Item> {
        let off = self.pos;
        if self.bytes.len() - off < 2 {
            if self.bytes.len() == off {
                return None; // clean end
            }
            self.pos = self.bytes.len(); // one error, then stop (never loop)
            return Some(Err(TapError::Truncated {
                offset: off,
                need: 2 - (self.bytes.len() - off),
            }));
        }
        let len = u16::from_le_bytes([self.bytes[off], self.bytes[off + 1]]) as usize;
        if len < 2 {
            // A block holds flag + data + checksum, so at least 2 bytes
            // after the length; 0/1 would frame nothing.
            self.pos = self.bytes.len();
            return Some(Err(TapError::Truncated {
                offset: off + 2,
                need: 0,
            }));
        }
        let body_off = off + 2;
        let body_len = len; // flag + data + checksum, all after the length
        if self.bytes.len() - body_off < body_len {
            self.pos = self.bytes.len();
            return Some(Err(TapError::Truncated {
                offset: body_off,
                need: body_len - (self.bytes.len() - body_off),
            }));
        }
        let flag_byte = self.bytes[body_off];
        let flag = match flag_byte {
            0x00 => BlockFlag::Header,
            0xFF => BlockFlag::Data,
            _ => {
                self.pos = self.bytes.len();
                return Some(Err(TapError::BadFlag {
                    offset: body_off,
                    flag: flag_byte,
                }));
            }
        };
        let data = &self.bytes[body_off + 1..body_off + body_len - 1]; // checksum excluded
        let got = self.bytes[body_off + body_len - 1];
        let expected = data.iter().fold(flag_byte, |acc, &b| acc ^ b);
        if got != expected {
            self.pos = self.bytes.len();
            return Some(Err(TapError::BadChecksum {
                offset: body_off,
                expected,
                got,
            }));
        }
        self.pos = body_off + body_len;
        Some(Ok(TapBlock { flag, data }))
    }
}

impl<'a> TapReader<'a> {
    /// The next block's body bytes exactly as they lie on the tape — flag, data
    /// and the XOR parity byte — framed by the 2-byte length, with NO checksum
    /// or flag validation. The EAR feed wants the tape's bytes verbatim so a
    /// corrupted block reaches the ROM's loader (which reports its own tape
    /// error) instead of being rejected here; header parsing keeps using the
    /// validating [`Iterator`](TapReader) above. `None` at a clean end; a
    /// truncated tail yields one `Truncated` error (framing needs the length).
    pub fn next_raw(&mut self) -> Option<Result<&'a [u8], TapError>> {
        let off = self.pos;
        if self.bytes.len() - off < 2 {
            if self.bytes.len() == off {
                return None; // clean end
            }
            self.pos = self.bytes.len(); // one error, then stop (never loop)
            return Some(Err(TapError::Truncated {
                offset: off,
                need: 2 - (self.bytes.len() - off),
            }));
        }
        let len = u16::from_le_bytes([self.bytes[off], self.bytes[off + 1]]) as usize;
        if len < 2 {
            // A block holds flag + data + checksum, so at least 2 bytes after
            // the length; 0/1 would frame nothing.
            self.pos = self.bytes.len();
            return Some(Err(TapError::Truncated {
                offset: off + 2,
                need: 0,
            }));
        }
        let body_off = off + 2;
        if self.bytes.len() - body_off < len {
            self.pos = self.bytes.len();
            return Some(Err(TapError::Truncated {
                offset: body_off,
                need: len - (self.bytes.len() - body_off),
            }));
        }
        self.pos = body_off + len;
        Some(Ok(&self.bytes[body_off..body_off + len]))
    }
}
