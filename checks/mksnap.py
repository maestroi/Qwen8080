#!/usr/bin/env python3
"""M5a fixture generator — small crafted snapshot files the headless run
boots from, per GOAL's formats (World of Spectrum FAQ formats.htm SNA table
and z80format.htm v1/v2/3 + the `ED ED xx yy` compression). The program:
`ld a,4; out (0xFE),a; jp self` at 0xC000 — border green (colour 4), so the
border pixel of a headless screenshot proves the snapshot ran. Writes into
fixtures/mksnap/ (gitignored). Usage: mksnap.py [hello|attr]."""
import os
import sys

PROG_ADDR = 0xC000
PROG = bytes([0x3E, 0x04, 0xD3, 0xFE, 0xC3, 0x00, 0xC0])  # jp 0xC000 = self
SP = 0xFF00


def ram_image():
    """The 48K RAM (0x4000-0xFFFF): the program at 0xC000, the rest zero."""
    ram = bytearray(49152)
    ram[PROG_ADDR - 0x4000:PROG_ADDR - 0x4000 + len(PROG)] = PROG
    return ram


def z80_compress(data):
    """`ED ED xx yy` (yy repeated xx times) for runs of at least five equal
    bytes; ED runs of two or more as `ED ED nn ED`; a literal ED followed by
    a coded run keeps one byte of the run literal (the spec's `ED 6*00` ->
    `ED 00 ED ED 05 00` rule)."""
    out = bytearray()
    i = 0
    prev_ed = False
    while i < len(data):
        n = 1
        while i + n < len(data) and data[i + n] == data[i]:
            n += 1
        v = data[i]
        if v == 0xED and n >= 2:
            left = n
            while left > 0:
                c = min(left, 255)
                out += bytes([0xED, 0xED, c, 0xED])
                left -= c
            i += n
            prev_ed = True
            continue
        if n >= 5 and not (prev_ed and n < 6):
            left = n - 1 if prev_ed else n
            if prev_ed:
                out.append(v)
            while left >= 5:
                c = min(left, 255)
                out += bytes([0xED, 0xED, c, v])
                left -= c
            out += bytes([v]) * left
            i += n
            prev_ed = False
            continue
        out.append(v)
        prev_ed = v == 0xED
        i += 1
    return bytes(out)


def make_sna(path):
    """27-byte header (I; HL',DE',BC',AF'; HL,DE,BC,IY,IX; interrupt byte
    bit 2 = IFF2, bit 0 = EI; R; AF,SP; IntMode; BorderColor) + 49152 RAM;
    the PC sits on the stack at SP, restarted with RETN."""
    h = bytearray(27)
    h[19] = 0x05  # IFF1 (bit 0) + IFF2 (bit 2)
    h[23] = SP & 0xFF
    h[24] = SP >> 8
    h[25] = 1  # IM 1
    h[26] = 0  # border black — the program sets green
    ram = bytearray(ram_image())
    ram[SP - 0x4000] = PROG_ADDR & 0xFF  # PC little-endian at [SP]
    ram[SP - 0x4000 + 1] = PROG_ADDR >> 8
    with open(path, "wb") as f:
        f.write(h)
        f.write(ram)


def make_z80(path):
    """Version 1: the 30-byte header with the PC at bytes 6-7, then the 48K
    compressed (flags bit 5), ended by `00 ED ED 00`."""
    h = bytearray(30)
    h[6] = PROG_ADDR & 0xFF
    h[7] = PROG_ADDR >> 8
    h[8] = SP & 0xFF
    h[9] = SP >> 8
    h[12] = 0x20  # flags: bit 5 = compressed
    h[27] = 1  # IFF1
    h[28] = 1  # IFF2
    h[29] = 1  # IM 1
    with open(path, "wb") as f:
        f.write(h)
        f.write(z80_compress(ram_image()))
        f.write(bytes([0x00, 0xED, 0xED, 0x00]))


def main():
    mode = sys.argv[1] if len(sys.argv) > 1 else "hello"
    d = os.path.join(os.path.dirname(__file__), "..", "fixtures", "mksnap")
    os.makedirs(d, exist_ok=True)
    if mode == "hello":
        make_sna(os.path.join(d, "hello.sna"))
        make_z80(os.path.join(d, "hello.z80"))
        print("wrote fixtures/mksnap/hello.sna hello.z80")
    else:
        sys.exit("mksnap: unknown mode (hello)")


if __name__ == "__main__":
    main()
