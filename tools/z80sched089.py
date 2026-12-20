#!/usr/bin/env python3
"""z80doc test 089 (.ldir_nop) schedule-only model, from the fixture bytes.

idea.asm's test init copies vector <- vec1, counter <- vec2, countmask <-
vec2 again: `.copy` pushes/pops HL and BC around its LDIR, so the second
and third copies both read the same HL (vec2); the `add hl,bc` after the
third copy only positions the later shiftmask copy at vec3. (Prior sims
used vec3 as countmask; the live counter/countmask dump at the .opcode
visits shows countmask == vec2, and this model reproduces all five
pre-LDIR states exactly.)

Passes 0-4 are counter-only (shifter cleared at init, not yet advanced).
Pass 4 is the fork: BC=0, F=0xff (Z=1), DE=0x8330, HL=0x880c, SP=0xc000.
A documented 65536-iteration LDIR then rotates memory by DE-HL = -0x4dc,
writing .continue (0x8333) from pre-copy bytes 0x880f..0x8813: data.sp
high (0xc0, saved by pass 3's .continue) and the .jump stub
03 c3 33 83 -> `c0 03 c3 33 83` = RET NZ / INC BC / JP 0x8333. With Z=1
the loop reads no RAM and never exits. Exit 0 = fork state and corrupted
.continue as derived; 1 = a premise (vec bytes, countmask rule, or
rotation) does not hold.
"""
import sys

# vec lines from tests.asm .ldir_nop (op1..op4, f, a, bc, de, hl, ix, iy,
# mem, sp; dw little-endian). DE = self+1 = 0x8330, HL = mem = 0x880c.
VEC1 = bytes.fromhex("edb00000 ff aa 0000 30 83 0c 88 88 dd 77 fd 00 00 00 c0")
VEC2 = bytes.fromhex("00000000 00 09 0100 0000 0000 0000 0000 0900 0000")
VEC3 = bytes.fromhex("00000000 ff f6 feff 0000 0000 0000 0000 0000 0000")

VECTOR, COUNTER, COUNTMASK = VEC1, bytearray(VEC2), VEC2  # countmask = vec2
SHIFTER = bytearray(21)  # shifter[1..20] cleared by .clear at test init


def combine() -> bytes:
    return bytes(VECTOR[i] ^ COUNTER[i] ^ SHIFTER[i + 1] for i in range(20))


def countloop() -> bool:
    """idea.asm .countloop: first nonzero counter byte is dec-and-masked;
    zero bytes are reloaded from countmask. True -> another pass."""
    l = e = 0
    for _ in range(20):
        a = COUNTER[e]
        if a == 0:
            COUNTER[e] = COUNTMASK[l]
            l += 1
            e += 1
            continue
        COUNTER[e] = ((a - 1) & 0xFF) & COUNTMASK[l]
        return True
    return False


def passes(n: int):
    for p in range(n):
        out = combine()
        d = out[4:]
        yield {
            "p": p,
            "op": out[:4],
            "f": d[0], "a": d[1],
            "bc": d[2] | d[3] << 8, "de": d[4] | d[5] << 8,
            "hl": d[6] | d[7] << 8, "ix": d[8] | d[9] << 8,
            "iy": d[10] | d[11] << 8, "mem": d[12] | d[13] << 8,
            "sp": d[14] | d[15] << 8,
        }
        if not countloop():
            break


def main() -> int:
    got = list(passes(5))
    want = [
        dict(f=0xFF, a=0xA3, bc=0x0001, de=0x8330, hl=0x880C, ix=0xDD88,
             iy=0xFD77, mem=0x0009, sp=0xC000),
        dict(f=0xFF, a=0xA2, bc=0x0001, de=0x8330, hl=0x880C, ix=0xDD88,
             iy=0xFD77, mem=0x0009, sp=0xC000),
        dict(f=0xFF, a=0xAB, bc=0x0001, de=0x8330, hl=0x880C, ix=0xDD88,
             iy=0xFD77, mem=0x0009, sp=0xC000),
        dict(f=0xFF, a=0xAA, bc=0x0001, de=0x8330, hl=0x880C, ix=0xDD88,
             iy=0xFD77, mem=0x0009, sp=0xC000),
        dict(f=0xFF, a=0xA3, bc=0x0000, de=0x8330, hl=0x880C, ix=0xDD88,
             iy=0xFD77, mem=0x0009, sp=0xC000),
    ]
    for g, w in zip(got, want):
        for k, v in w.items():
            if g[k] != v:
                print(f"pass {g['p']}: {k} got {g[k]:#06x} want {v:#06x}")
                return 1
    fork = got[4]
    assert fork["op"] == bytes.fromhex("edb00000"), fork["op"].hex()
    # 65536-iteration LDIR: dest[i] <- pre-copy src[i], src = dest + (HL-DE).
    # Pre-copy bytes that land on .continue (0x8333..0x8337): data.sp high
    # at 0x880f (0xc0, SP=c000 saved by pass 3) and .jump stub at 0x8810.
    pre = {0x880F: 0xC0, 0x8810: 0x03, 0x8811: 0xC3, 0x8812: 0x33,
           0x8813: 0x83, 0x880D: 0x00, 0x880E: 0x00}  # 0x880d/e: mem-hi, sp-lo
    off = (fork["hl"] - fork["de"]) & 0xFFFF
    cont = bytes(pre[off + 0x8333 + i] for i in range(5))
    if cont != bytes.fromhex("c003c33383"):
        print(f".continue after fork LDIR: {cont.hex(' ')} want c0 03 c3 33 83")
        return 1
    print("fork pass 4: f=ff a=a3 bc=0000 de=8330 hl=880c ix=dd88 iy=fd77 sp=c000")
    print(".continue after BC=0 LDIR: c0 03 c3 33 83 (RET NZ / INC BC / JP 0x8333, Z=1 livelock)")
    print("z80sched089: OK (5 passes + fork geometry)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
