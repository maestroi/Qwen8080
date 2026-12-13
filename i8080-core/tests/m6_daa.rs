//! M6 ground truth: the 8080EXM `<daa,cma,stc,cmc>` group oracle.
//!
//! 8080EXM.COM applies each instruction of the group to its own preloaded
//! machine state and accumulates a 32-bit CRC (8080EXM.MAC `updcrc`,
//! `initcrc` = FF FF FF FF) over the post-test state of every application.
//! The expected CRC is documented in 8080EXM.MAC:
//! `db 0BBh, 03Fh, 003h, 00Ch  ; expected crc` for `<daa,cma,stc,cmc>`,
//! i.e. 0xBB3F030C — a hardware-derived value the exerciser compares
//! against. Empirically (verified against the harness's own reported
//! values 12DA49A1 and 701A0BB6) the harness CRC equals the bitwise
//! complement of the standard CRC-32 (zlib polynomial) over the record
//! stream, so the assertion below is `!crc32(stream) == 0xBB3F030C`.
//!
//! This test reproduces that group through the public `Cpu` API:
//!
//! - 16,384 cases. Case n preloads A = 0x8E ^ (n >> 6) and
//!   F = 0x04 ^ (n & 7) ^ 0x10*((n>>3)&1) ^ 0x40*((n>>4)&1) ^ 0x80*((n>>5)&1).
//!   (The EXM harness derives the per-case state from the group's base
//!   record with its counter/shifter masks; this enumeration was verified
//!   against the EXM trace: all 256 accumulator values x 64 raw flag
//!   values, bit 1 free — i.e. every (A, AC, CY) DAA input state.)
//! - Each case applies DAA (0x27), CMA (0x2F), STC (0x37), CMC (0x3F) in
//!   that order, each instruction independently from the same preloaded
//!   state — the harness reloads the state before every instruction.
//! - The CRC accumulates 16 bytes per application: the state prefix from
//!   the group's tstr record (memop 0x2141, HL 0xA559 in the iy/ix/hl
//!   slots, DE 0x8D5B, BC 0x9079 — `41 21 59 A5 59 A5 59 A5 5B 8D 79 90`),
//!   then the post-test F, A and SP (0x299D, constant: none of the four
//!   instructions touches SP).
//!
//! State is applied with a four-instruction driver run on the real CPU:
//! `LXI SP,0x200; POP PSW; <op>; PUSH PSW` — POP PSW loads (F, A) from the
//! state buffer, the op executes, PUSH PSW stores the post-op (F, A) back.
//! NOPs and the harness's carry-preservation trick that follow the real op
//! do not change A/F, so the pushed byte equals the op's own flag byte.

use i8080_core::{Bus, Cpu};

/// Standard CRC-32 (reflected polynomial 0xEDB88320, init/final XOR like
/// zlib.crc32). 8080EXM's updcrc reports the complement of this over the
/// state records (verified against its own reported values).
fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, entry) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
        *entry = c;
    }
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc = table[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    !crc
}

struct Ram {
    mem: [u8; 0x10000],
}

impl Bus for Ram {
    fn read(&mut self, addr: u16) -> u8 {
        self.mem[addr as usize]
    }
    fn write(&mut self, addr: u16, v: u8) {
        self.mem[addr as usize] = v;
    }
}

/// Apply one op to preloaded (a, f); returns the post-op (f, a) as the
/// harness would see them (PUSH PSW of the post-op state).
fn apply_op(ram: &mut Ram, op: u8, a: u8, f: u8) -> (u8, u8) {
    ram.mem[0x0000] = 0x31; // LXI SP, 0x0200
    ram.mem[0x0001] = 0x00;
    ram.mem[0x0002] = 0x02;
    ram.mem[0x0003] = 0xF1; // POP PSW: F <- [SP], A <- [SP+1]
    ram.mem[0x0004] = op; // the instruction under test
    ram.mem[0x0005] = 0xF5; // PUSH PSW: [SP-1] <- A, [SP-2] <- F
    ram.mem[0x0200] = f;
    ram.mem[0x0201] = a;
    let mut cpu = Cpu::new();
    for _ in 0..4 {
        cpu.step(ram);
    }
    (ram.mem[0x0200], ram.mem[0x0201])
}

/// Preload + DAA, returning (post-op F, post-op A).
fn daa(ram: &mut Ram, a: u8, f: u8) -> (u8, u8) {
    apply_op(ram, 0x27, a, f)
}

#[test]
fn exm_daa_group_crc_matches_reference() {
    // State prefix from the group's tstr record: memop=0x2141, then the iy,
    // ix and hl slots (copies of HL=0xA559), DE=0x8D5B, BC=0x9079.
    let prefix: [u8; 12] = [
        0x41, 0x21, 0x59, 0xA5, 0x59, 0xA5, 0x59, 0xA5, 0x5B, 0x8D, 0x79, 0x90,
    ];
    let ops = [0x27u8, 0x2F, 0x37, 0x3F]; // DAA, CMA, STC, CMC
    let mut ram = Ram { mem: [0; 0x10000] };
    let mut stream = Vec::with_capacity(16384 * 4 * 16);
    for n in 0..16384u32 {
        let a = 0x8E ^ ((n >> 6) as u8);
        let j = (n & 63) as u8;
        let mut f = 0x04 ^ (j & 7);
        if (j >> 3) & 1 != 0 {
            f ^= 0x10;
        }
        if (j >> 4) & 1 != 0 {
            f ^= 0x40;
        }
        if (j >> 5) & 1 != 0 {
            f ^= 0x80;
        }
        for &op in &ops {
            let (f1, a1) = apply_op(&mut ram, op, a, f);
            stream.extend_from_slice(&prefix);
            stream.push(f1);
            stream.push(a1);
            stream.push(0x9D); // SP lo
            stream.push(0x29); // SP hi
        }
    }
    // 0xBB3F030C: the expected crc documented in 8080EXM.MAC for
    // <daa,cma,stc,cmc>. A broken DAA model finds 0x701A0BB6.
    assert_eq!(
        !crc32(&stream),
        0xBB3F_030C,
        "8080EXM <daa,cma,stc,cmc> group CRC"
    );
}

#[test]
fn daa_manual_example() {
    // Intel 8080 manual DAA example (3-19): A=9Bh from 93+08, then the
    // instruction's own corrections: lower nibble B>9 -> +6 -> A1h; upper
    // nibble A>9 -> +60h -> 01h with carry; result A=01h, CY=1, AC=1.
    let mut ram = Ram { mem: [0; 0x10000] };
    // f = AC(0x10) | bit1(0x02) | CY(0x01) = 0x13
    let (f1, a1) = daa(&mut ram, 0x9B, 0x13);
    assert_eq!(a1, 0x01, "DAA result for the manual example");
    assert_eq!(f1 & 0x11, 0x11, "AC and CY set after the manual example");
}

#[test]
fn daa_vectors_from_the_exm_oracle() {
    let mut ram = Ram { mem: [0; 0x10000] };
    // The EXM group covers every (A, AC, CY) input; these vectors pin the
    // behaviours the group's CRC proved, including the two that a
    // half-carry-triggered upper correction gets wrong:
    //
    // A=0Fh, AC=0, CY=0: lower nibble F>9 -> +6 -> 15h; the first add's
    // carry-out of bit 7 is 0 and CY is 0, so NO upper correction: A=15h,
    // CY=0, AC=1, P=0 (15h has three 1-bits), i.e. f=12h — the half-carry
    // alone must not trigger the +60h step.
    let (f1, a1) = daa(&mut ram, 0x0F, 0x02);
    assert_eq!((f1, a1), (0x12, 0x15), "DAA 0Fh: no upper correction");
    //
    // A=9Ah (TST8080's `MVI A,09AH / DAA`): lower nibble A>9 -> +6 -> A0h;
    // upper nibble A>9 -> +60h -> 00h with carry: A=00h, CY=1, AC=1, Z=1,
    // P=1 (even), i.e. f=57h. The fix must not regress this.
    let (f1, a1) = daa(&mut ram, 0x9A, 0x02);
    assert_eq!((f1, a1), (0x57, 0x00), "DAA 9Ah: TST8080 case");
    //
    // A=FAh, AC=0, CY=0: lower nibble A>9 -> +6 -> 100h: A1=00h with
    // carry-out of bit 7; that carry is part of the upper test, so the
    // +60h step runs: A=60h, CY=1, AC=1.
    let (f1, a1) = daa(&mut ram, 0xFA, 0x02);
    assert_eq!((f1, a1), (0x17, 0x60), "DAA FAh: first-add carry triggers");
}
