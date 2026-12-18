#!/usr/bin/env python3
"""z80doc CRC model — folds the harness's per-iteration data-region bytes.

Needs a SWEEP_LOG tracer hook in i8080-cli's run_budget (spectrum.rs,
temporary — revert after use): at op_addr in 0x832F..0x8332 print
`V <cycles> <b0..b3>` (the .opcode region bytes at 0x832F..0x8332), and at
op_addr == 0x8362 (.next) print `D <cycles> <16 bytes at 0x8800>` (the
data region after the iteration: [F&mask, A, C, B, E, D, L, H, IXL, IXH,
IYL, IYH, mem, mem+1, sp, sp+1]). Run e.g. 12000 frames:
SWEEP_LOG=1 ./target/release/i8080 spectrum <tap> --headless --frames 12000
2>log. The harness (idea.asm) folds each iteration's 16 data bytes through
the reflected CRC-32 table walk at 0x8400 (crctab.asm), init FFFFFFFF, no
final inversion; the doc CRCs (tests.asm) are those raw outputs.

Usage: python3 tools/crcmodel.py <sweep-log>
Anchors (12000-frame log, post ED-NEG-family fix): 011 NEG = 2304
iterations -> E6ED5F0D (doc, passes); 012 NEG' = 136 iterations (ED
44/4C/54/5C/64/6C/74/7C x 17) -> 6B734A21 (doc). Pre-fix 012 folded to
B08415E4 (what the screen showed). Test windows split at the first ED 7C
iteration; the shifter's own `neg` at 0x8382 never enters .opcode, so
opcode-region dumps alone identify the iterations.
"""
import sys

TAB = []
for i in range(256):
    c = i
    for _ in range(8):
        c = (c >> 1) ^ (0xEDB88320 if c & 1 else 0)
    TAB.append(c)

def fold(iters):
    crc = 0xFFFFFFFF
    for _, data in iters:
        for b in data:
            crc = (crc >> 8) ^ TAB[(crc ^ b) & 0xFF]
    return crc

def main(path):
    its, last_v = [], None
    for line in open(path):
        p = line.split()
        if p[0] == 'V':
            last_v = [int(x, 16) for x in p[2:6]]
        elif p[0] == 'D':
            its.append((int(p[1]), last_v, [int(x, 16) for x in p[2:18]]))
    s7c = min(i[0] for i in its if i[1][0] == 0xED and i[1][1] == 0x7C)
    p011 = [i for i in its if i[1][0] == 0xED and i[1][1] == 0x44 and i[0] < s7c]
    p012 = [i for i in its if i[0] >= s7c and i[1][0] == 0xED]
    for name, ps, want in (("011", p011, 0xE6ED5F0D), ("012", p012, 0x6B734A21)):
        got = fold((c, d) for c, _, d in ps)
        print(f"{name}: {len(ps)} iterations crc={got:08X} doc={want:08X} "
              f"{'MATCH' if got == want else 'DIFF'}")

if __name__ == "__main__":
    main(sys.argv[1])