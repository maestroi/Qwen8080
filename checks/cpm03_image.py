#!/usr/bin/env python3
"""M3 independent reader: verify a CP/M 2.2 disk image without any of the
project's code.

Usage: python3 checks/cpm03_image.py <image> [--tools DIR]

Ground truth (references, not this product):
- GOAL.md: 256,256 bytes (77 tracks x 26 sectors x 128); 8" IBM 3740 skew
  1,7,13,19,25,5,11,17,23,3,9,15,21,2,8,14,20,26,6,12,18,24,4,10,16,22;
  CCP at E400h, BDOS at EC00h, BIOS at FA00h; the nine tools PIP, ED, ASM,
  LOAD, STAT, DDT, DUMP, SUBMIT, XSUB.
- CBIOS.ASM / OS3BDOS.ASM (cpm2-plm.zip): wboot loads 44 system sectors
  from track 0 logical sector 1 up; the DPB is the 15-byte
  26,3,7,0,242,63,192,16,2 block; the directory sits at track 2
  ("offset 2"), 64 entries of 32 bytes, empty = 0E5h, the entry's byte 0 is
  the disk/user byte BDOS's search compares with the FCB (00h), byte 12 the
  extent, byte 15 the record count and byte 16 the disk map (OS3BDOS.ASM's
  extnum/reccnt/dskmap constants; the real 22srcimg disks carry 00h at byte
  0 and the record count at byte 15), the disk map starts at block 2
  (the directory owns blocks 0-1; 22srcimg's real disks confirm).
- The directory is stored skewed like all data (22srcimg carries directory
  record 1 at physical sector TRANS[1], not at the linear offset).
- The tools' bytes are the committed cpm/tools/*.COM files (cpm22-b.zip).

Exits 0 with "cpm03_image: PASS", 1 with "cpm03_image: FAIL: why".
"""
import math
import os
import sys

SPT, SECS = 26, 128
TRANS = [1, 7, 13, 19, 25, 5, 11, 17, 23, 3, 9, 15, 21, 2, 8, 14,
         20, 26, 6, 12, 18, 24, 4, 10, 16, 22]
TOOLS = ["PIP", "ED", "ASM", "LOAD", "STAT", "DDT", "DUMP", "SUBMIT", "XSUB"]
DPB = bytes([26, 0, 3, 7, 0, 242, 0, 63, 0, 192, 0, 16, 0, 2, 0])

def fail(why):
    print(f"cpm03_image: FAIL: {why}")
    sys.exit(1)

def phys(img, track, logical):
    """Offset of logical sector `logical` on `track`, skew applied."""
    off = (track * SPT + TRANS[logical] - 1) * SECS
    return img[off:off + SECS]

def main():
    if len(sys.argv) < 2:
        fail("usage: cpm03_image.py <image> [--tools DIR]")
    path = sys.argv[1]
    tools_dir = os.path.join(os.path.dirname(os.path.abspath(__file__)),
                             "..", "cpm", "tools")
    if "--tools" in sys.argv:
        tools_dir = sys.argv[sys.argv.index("--tools") + 1]

    img = open(path, "rb").read()
    if len(img) != 77 * SPT * SECS:
        fail(f"image is {len(img)} bytes, want {77 * SPT * SECS}")

    # System tracks: track 0 logical 0 (IPL area) and track 1 logical 25
    # (spare) are zero; the 44 CCP+BDOS sectors and the 6 BIOS sectors are
    # written (CCP starts with a jmp at E400h = track 0 logical 1).
    if any(phys(img, 0, 0)):
        fail("track 0 logical 0 (IPL area) is not zero")
    if any(phys(img, 1, 25)):
        fail("track 1 logical 25 (spare) is not zero")
    if phys(img, 0, 1)[0] != 0xC3:
        fail("CCP at E400h does not start with a jmp")
    sys_area = b"".join(phys(img, 0, l) for l in range(1, SPT))
    sys_area += b"".join(phys(img, 1, l) for l in range(0, 19))
    if not any(sys_area):
        fail("the 44 system sectors (CCP+BDOS) are all zero")

    # BIOS at FA00h: 17 jmp vectors, the skew table and the DPB. The
    # tables span skewed sectors, so read them sector by sector (the BIOS
    # occupies track 1 logical 19..24; vectors 0..51, dpbase 51..115,
    # trans 115..141, dpblk 141..156).
    s0 = phys(img, 1, 19)
    s1 = phys(img, 1, 20)
    for i in range(17):
        if s0[i * 3] != 0xC3:
            fail(f"BIOS vector {i} at FA00h is not a jmp")
    trans = s0[115:128] + s1[0:13]
    if list(trans) != TRANS:
        fail(f"skew table at FA00h+{115} is {list(trans)}, want {TRANS}")
    dpb = s1[13:28]
    if dpb != DPB:
        fail(f"DPB at FA00h+141 is {dpb.hex()}, want {DPB.hex()}")

    # Directory at track 2: nine tool entries, then the 0E5h marker.
    # Entry i lives in logical sector i//4, byte (i%4)*32.
    def entry(i):
        sec = i // 4
        o = (i % 4) * 32
        return phys(img, 2, sec)[o:o + 32]

    block = 2  # the directory owns blocks 0-1
    for i, name in enumerate(TOOLS):
        e = entry(i)
        data = open(os.path.join(tools_dir, name + ".COM"), "rb").read()
        rc = math.ceil(len(data) / SECS)
        blocks = math.ceil(len(data) / 1024)
        want_name = (name + " " * 8)[:8].encode()
        if e[0] != 0:
            fail(f"{name}: disk/user byte {e[0]}, want 0")
        if e[1:9] != want_name:
            fail(f"{name}: name field {e[1:9]!r}, want {want_name!r}")
        if e[9:12] != b"COM":
            fail(f"{name}: extension {e[9:12]!r}, want b'COM'")
        if e[12:16] != bytes([0, 0x80, 0, rc]):
            fail(f"{name}: EX/ubytes/modnum/reccnt {e[12:16].hex()}, "
                 f"want 008000{rc:02x}")
        want_map = bytes((block + j) & 0xFF if j < blocks else 0
                         for j in range(16))
        if e[16:32] != want_map:
            fail(f"{name}: disk map {e[16:32].hex()}, want {want_map.hex()}")
        # The mapped blocks hold the tool's bytes, arecord 8b+j//128.
        for j in range(0, len(data), SECS):
            r = block * 8 + j // SECS
            t, l = 2 + r // SPT, r % SPT
            off = (t * SPT + TRANS[l] - 1) * SECS + j % SECS
            chunk = data[j:j + SECS]
            if img[off:off + len(chunk)] != chunk:
                fail(f"{name}: data at block {block + j // 1024} "
                     f"(arecord {r}) does not match {name}.COM")
        block += blocks
    if block > 243:
        fail(f"tools need {block} blocks, the disk has 243")
    for i in range(len(TOOLS), 64):
        if entry(i) != b"\xE5" * 32:
            fail(f"directory entry {i} is not the 0E5h empty marker")

    print("cpm03_image: PASS")

if __name__ == "__main__":
    main()