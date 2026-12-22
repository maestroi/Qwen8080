#!/usr/bin/env python3
"""Scratch model for the z80full-only failures (007/008, 071/072, 089/090,
098/099): schedule pass + opcode model, CRC over all 16 data bytes (no
maskflags). Parameterized over the undocumented-flag hypotheses so a
variant can be checked against the stored `all` CRCs from tests.asm.

Usage: python3 tools/z80full_model.py [variant...]
Prints got vs expected for each test; exit 0 iff all match.
"""
import sys
sys.path.insert(0, "tools")
from z80harness import Schedule, Machine, CRC_TABLE

# vec: op1..op4, f, a, bc, de, hl, ix, iy, mem, sp (20 bytes)
def V(op, f, a, bc, de, hl, ix, iy, mem, sp):
    return bytes(op) + bytes([f, a]) + b"".join(
        x.to_bytes(2, "little") for x in (bc, de, hl, ix, iy, mem, sp))

TESTS = {
    7: ("SCF+CCF", V([0x37, 0x3F, 0, 0], 0xFF, 0xAA, 0xBBCC, 0xDDEE, 0x4411, 0xDD88, 0xFD77, 0x1234, 0xC000),
        V([0, 0, 0, 0], 0xFF, 0x28, 0, 0, 0, 0, 0, 0, 0),
        V([0, 0, 0, 0], 0x00, 0xD7, 0, 0, 0, 0, 0, 0, 0), 0x9086496C),
    8: ("CCF+SCF", V([0x3F, 0x37, 0, 0], 0xFF, 0xAA, 0xBBCC, 0xDDEE, 0x4411, 0xDD88, 0xFD77, 0x1234, 0xC000),
        V([0, 0, 0, 0], 0xFF, 0x28, 0, 0, 0, 0, 0, 0, 0),
        V([0, 0, 0, 0], 0x00, 0xD7, 0, 0, 0, 0, 0, 0, 0), 0x45FC79B5),
    71: ("BIT N,(HL)", V([0xCB, 0x46, 0, 0], 0xFF, 0xAA, 0xBBCC, 0xDDEE, 0x880C, 0xDD88, 0xFD77, 0x1234, 0xC000),
         V([0x00, 0x38, 0, 0], 0x28, 0x00, 0, 0, 0, 0, 0, 0x0028, 0),
         V([0, 0, 0, 0], 0xD7, 0x00, 0, 0, 0x0001, 0, 0, 0x00D7, 0), 0x7F6E6FAE),
    72: ("BIT N,[R,(HL)]", V([0xCB, 0x40, 0, 0], 0xFF, 0xAA, 0xBBCC, 0xDDEE, 0x880C, 0xDD88, 0xFD77, 0x1234, 0xC000),
         V([0x00, 0x3F, 0, 0], 0x28, 0x00, 0, 0, 0, 0, 0, 0, 0),
         V([0, 0, 0, 0], 0xD7, 0x00, 0xFFFF, 0xFFFF, 0, 0, 0, 0, 0), 0xB0777901),
    89: ("LDIR->NOP'", V([0xED, 0xB0, 0, 0], 0xFF, 0xAA, 0x0000, 0x832C, 0x880C, 0xDD88, 0xFD77, 0x0000, 0xC000),
         V([0, 0, 0, 0], 0x00, 0x09, 0x0001, 0, 0, 0, 0, 0x0009, 0),
         V([0, 0, 0, 0], 0xFF, 0xF6, 0xFFFE, 0, 0, 0, 0, 0, 0), 0xCC93B5EC),
    90: ("LDDR->NOP'", V([0xED, 0xB8, 0, 0], 0xFF, 0xAA, 0x0000, 0x832C, 0x880C, 0xDD88, 0xFD77, 0x0000, 0xC000),
         V([0, 0, 0, 0], 0x00, 0x09, 0x0001, 0, 0, 0, 0, 0x0009, 0),
         V([0, 0, 0, 0], 0xFF, 0xF6, 0xFFFE, 0, 0, 0, 0, 0, 0), 0xCD491C09),
    98: ("INI", V([0xED, 0xA2, 0, 0], 0xFF, 0xAA, 0x00FE, 0xDDEE, 0x880C, 0xDD88, 0xFD77, 0x1234, 0xC000),
         V([0, 0, 0, 0], 0x00, 0x00, 0xFF00, 0, 0, 0, 0, 0, 0),
         V([0, 0, 0, 0], 0xFF, 0x00, 0, 0, 0x0001, 0, 0, 0, 0), 0x03DA7534),
    99: ("IND", V([0xED, 0xAA, 0, 0], 0xFF, 0xAA, 0x00FE, 0xDDEE, 0x880C, 0xDD88, 0xFD77, 0x1234, 0xC000),
         V([0, 0, 0, 0], 0x00, 0x00, 0xFF00, 0, 0, 0, 0, 0, 0),
         V([0, 0, 0, 0], 0xFF, 0x00, 0, 0, 0x0001, 0, 0, 0, 0), 0x4C306B87),
}

# --- opcode-area extensions -------------------------------------------------
def run_area(m: Machine, variant: str):
    """Execute m's opcode area with SCF/CCF/CB-BIT variants; ED handled by
    the harness Machine (block_move/block_io patched via variant flags)."""
    guard = 0
    q = 0  # previous instruction modified flags? LD SP,(data.sp) -> 0
    while m.pc != 0x832F:
        guard += 1
        if guard > 10000:
            return f"guard pc={m.pc:04x}"
        op = m.read(m.pc)
        m.pc = (m.pc + 1) & 0xFFFF
        if op == 0x00:
            q = 0
            continue
        if op == 0x37:  # SCF
            m.f.cy = True; m.f.ac = False; m.f.n = False
            if variant == "scf_always_a":
                m.f.x = bool(m.a & 0x20); m.f.y = bool(m.a & 0x08)
            elif variant in ("scf_q", "fixed"):
                if q:
                    m.f.x = bool(m.a & 0x20); m.f.y = bool(m.a & 0x08)
                else:
                    m.f.x = m.f.x or bool(m.a & 0x20)
                    m.f.y = m.f.y or bool(m.a & 0x08)
            else:  # current core: q always 0
                m.f.x = m.f.x or bool(m.a & 0x20)
                m.f.y = m.f.y or bool(m.a & 0x08)
            q = 1
            continue
        if op == 0x3F:  # CCF
            old = m.f.cy
            m.f.ac = old; m.f.cy = not old; m.f.n = False
            if variant == "scf_always_a":
                m.f.x = bool(m.a & 0x20); m.f.y = bool(m.a & 0x08)
            elif variant in ("scf_q", "fixed"):
                if q:
                    m.f.x = bool(m.a & 0x20); m.f.y = bool(m.a & 0x08)
                else:
                    m.f.x = m.f.x or bool(m.a & 0x20)
                    m.f.y = m.f.y or bool(m.a & 0x08)
            else:
                m.f.x = m.f.x or bool(m.a & 0x20)
                m.f.y = m.f.y or bool(m.a & 0x08)
            q = 1
            continue
        if op == 0xCB:
            sub = m.read(m.pc); m.pc = (m.pc + 1) & 0xFFFF
            if (sub >> 6) == 1:  # BIT b,r
                r = sub & 7
                regs = [m.b(), m.bc & 0xFF, m.de >> 8, m.de & 0xFF,
                        m.hl >> 8, m.hl & 0xFF, m.read(m.hl), m.a]
                v = regs[r]
                bit = v & (1 << ((sub >> 3) & 7))
                m.f.z = bit == 0; m.f.p = bit == 0
                m.f.ac = True; m.f.n = False
                m.f.s = ((sub >> 3) & 7) == 7 and bit != 0
                if r == 6 and variant in ("bit_hl_hi", "fixed"):
                    src = m.hl >> 8
                elif variant == "bit_operand":
                    src = v
                elif r == 6:  # current core: wz (never updated -> 0)
                    src = 0
                else:
                    src = v
                m.f.x = bool(src & 0x20); m.f.y = bool(src & 0x08)
                q = 1
                continue
            return f"unhandled CB {sub:02x}"
        if op == 0xED:
            sub = m.read(m.pc); m.pc = (m.pc + 1) & 0xFFFF
            if sub in (0xA2, 0xAA):  # INI/IND (harness block_io uses self.c method)
                dec = bool(sub & 0x08)
                bc = m.bc
                tmp = 0xFF if bc & 1 else 0xBF
                m.write(m.hl, tmp)
                m.hl = (m.hl + (0xFFFF if dec else 1)) & 0xFFFF
                b_new = ((bc >> 8) - 1) & 0xFF
                m.bc = (b_new << 8) | (bc & 0xFF)
                c1 = ((bc & 0xFF) - 1) & 0xFF if dec else ((bc & 0xFF) + 1) & 0xFF
                m._block_io_flags(b_new, tmp + c1, tmp)
                # Harness _block_io_flags swaps X/Y vs Flags.byte(); core
                # places bit3->0x08, bit5->0x20. Undo the swap.
                m.f.x, m.f.y = m.f.y, m.f.x
                q = 1
                continue
            m.pc = (m.pc - 1) & 0xFFFF  # rewind: let m.ed() read sub itself
            prefix = m.pc - 1
            entry_bc, entry_hl, entry_de = m.bc, m.hl, m.de
            entry_f = m.f.byte()
            err = m.ed()
            if err:
                return err
            if m.pc == prefix and not variant.startswith("ldir_refetch"):
                # harness self-overwrite break: fall through past the
                # sub-opcode byte (core behaviour). ldir_refetch_* instead
                # re-fetches ED + the overwritten sub-opcode byte.
                m.pc = (prefix + 2) & 0xFFFF
            if sub in (0xB0, 0xB8) and (variant.startswith("ldir_") or variant == "fixed"):
                # Last byte moved sits at DE-step (DE already stepped).
                last = m.read((m.de - 1) & 0xFFFF) if sub == 0xB0 else m.read((m.de + 1) & 0xFFFF)
                n = (m.a + last) & 0xFF
                if variant == "fixed":
                    if m.bc == 0:
                        m.f.y = bool(n & 0x08); m.f.x = bool(n & 0x02)
                    else:
                        m.f.y = False; m.f.x = False
                elif variant.startswith("ldir_refetch_"):
                    suf = variant[len("ldir_refetch_"):]
                    if suf == "core":
                        m.f.y = bool(n & 0x08); m.f.x = bool(n & 0x02)
                    elif suf == "std":
                        m.f.y = bool(n & 0x08); m.f.x = bool(n & 0x20)
                    elif suf == "swap":
                        m.f.y = bool(n & 0x02); m.f.x = bool(n & 0x08)
                elif variant == "ldir_bc0":     # X/Y from n only when BC==0
                    if m.bc == 0:
                        m.f.y = bool(n & 0x08); m.f.x = bool(n & 0x02)
                    else:
                        m.f.y = False; m.f.x = False
                elif variant == "ldir_core":      # bit3=bit3(n), bit5=bit1(n)
                    m.f.y = bool(n & 0x08); m.f.x = bool(n & 0x02)
                elif variant == "ldir_std":     # bit3=bit3(n), bit5=bit5(n)
                    m.f.y = bool(n & 0x08); m.f.x = bool(n & 0x20)
                elif variant == "ldir_swap":    # bit3=bit1(n), bit5=bit3(n)
                    m.f.y = bool(n & 0x02); m.f.x = bool(n & 0x08)
                elif variant == "ldir_bit1bit5":  # bit3=bit1(n), bit5=bit5(n)
                    m.f.y = bool(n & 0x02); m.f.x = bool(n & 0x20)
                elif variant.startswith("ldir_f"):
                    # ldir_f<P><H><N>: P/H/N overrides; X/Y = core formula.
                    m.f.y = bool(n & 0x08); m.f.x = bool(n & 0x02)
                    p, h, nn = variant[6], variant[7], variant[8]
                    if p == "E":  # P = entry BC != 0 (BC after = entry-1)
                        m.f.p = (m.bc + 1) & 0xFFFF != 0
                    elif p == "1":
                        m.f.p = True
                    elif p == "0":
                        m.f.p = False
                    # p == "A": keep harness after-decrement P
                    if h == "1":
                        m.f.ac = True
                    elif h == "0":
                        m.f.ac = False
                    if nn == "1":
                        m.f.n = True
                    elif nn == "0":
                        m.f.n = False
                elif variant.startswith("ldir_h"):
                    # ldir_h<SRC><XBIT><YBIT>: SRC = value n is taken from
                    # (B=byte before step, A=byte after step, X=A^byte,
                    # P=A+byte, Q=A+after-byte); XBIT/YBIT = bit position.
                    last_after = m.read(m.hl)
                    srcv = {"B": last, "A": last_after,
                            "X": m.a ^ last, "P": (m.a + last) & 0xFF,
                            "Q": (m.a + last_after) & 0xFF}[variant[6]]
                    m.f.x = bool(srcv & (1 << int(variant[7])))
                    m.f.y = bool(srcv & (1 << int(variant[8])))
                elif variant.startswith("ldir_i"):
                    # ldir_i<ADDR><XBIT><YBIT>: X/Y from an address high
                    # byte (H=HL entry, D=DE entry, S=HL+DE entry, P=HL after,
                    # Q=DE after) or entering flags OR'd with n bits.
                    step = 1 if sub == 0xB0 else 0xFFFF
                    entry_hl = (m.hl - step) & 0xFFFF
                    entry_de = (m.de - step) & 0xFFFF
                    addrs = {"H": entry_hl >> 8, "D": entry_de >> 8,
                             "S": ((entry_hl + entry_de) & 0xFFFF) >> 8,
                             "P": m.hl >> 8, "Q": m.de >> 8}
                    srcv = addrs[variant[6]]
                    m.f.x = bool(srcv & (1 << int(variant[7])))
                    m.f.y = bool(srcv & (1 << int(variant[8])))
                elif variant.startswith("ldir_j"):
                    # ldir_j<XYVAR><P><H><N>: XYVAR is a ldir_h or ldir_i
                    # spec (e.g. P31, H35); P/H/N overrides as in ldir_f.
                    spec = variant[6:9]
                    if spec[0] in "BAXPQ":
                        last_after = m.read(m.hl)
                        srcv = {"B": last, "A": last_after,
                                "X": m.a ^ last, "P": (m.a + last) & 0xFF,
                                "Q": (m.a + last_after) & 0xFF}[spec[0]]
                    else:
                        step = 1 if sub == 0xB0 else 0xFFFF
                        entry_hl = (m.hl - step) & 0xFFFF
                        entry_de = (m.de - step) & 0xFFFF
                        srcv = {"H": entry_hl >> 8, "D": entry_de >> 8,
                                "S": ((entry_hl + entry_de) & 0xFFFF) >> 8,
                                "P": m.hl >> 8, "Q": m.de >> 8}[spec[0]]
                    m.f.x = bool(srcv & (1 << int(spec[1])))
                    m.f.y = bool(srcv & (1 << int(spec[2])))
                    p, h, nn = variant[9], variant[10], variant[11]
                    if p == "E":
                        m.f.p = (m.bc + 1) & 0xFFFF != 0
                    elif p == "1":
                        m.f.p = True
                    elif p == "0":
                        m.f.p = False
                    if h == "1":
                        m.f.ac = True
                    elif h == "0":
                        m.f.ac = False
                    if nn == "1":
                        m.f.n = True
                    elif nn == "0":
                        m.f.n = False
                elif variant.startswith("ldir_k"):
                    # ldir_k<SRC><XB><YB>: X/Y (F bit5/bit3) = bits XB/YB
                    # of a source byte. Sources: A, B (post), C (post),
                    # EB (entry B), EC (entry C), EF (entry F), L (last),
                    # LA (byte after HL step), H (HL hi post), h (HL lo
                    # post), D (DE hi post), d (DE lo post), P (A+last),
                    # Q (A+last_after), X (A^last), U (A^last_after),
                    # Z (A+last+1), W (A+last_after+1).
                    last_after = m.read(m.hl)
                    srcs = {"A": m.a, "B": m.bc >> 8, "C": m.bc & 0xFF,
                            "E": entry_bc >> 8, "F": entry_bc & 0xFF,
                            "G": entry_f, "L": last, "l": last_after,
                            "H": m.hl >> 8, "h": m.hl & 0xFF,
                            "D": m.de >> 8, "d": m.de & 0xFF,
                            "P": (m.a + last) & 0xFF,
                            "Q": (m.a + last_after) & 0xFF,
                            "X": m.a ^ last, "U": m.a ^ last_after,
                            "Z": (m.a + last + 1) & 0xFF,
                            "W": (m.a + last_after + 1) & 0xFF}
                    srcv = srcs[variant[6]]
                    m.f.x = bool(srcv & (1 << int(variant[7])))
                    m.f.y = bool(srcv & (1 << int(variant[8])))
                elif variant.startswith("ldir_mx") or variant.startswith("ldir_my"):
                    # ldir_mx/my<SRC><BIT><OP>: override only F bit5 (x)
                    # or F bit3 (y); the other keeps the core formula.
                    # OP: s=set from source bit, o=OR entry bit, x=XOR
                    # entry bit, a=AND entry bit, k=keep entry, c=clear.
                    last_after = m.read(m.hl)
                    srcs = {"A": m.a, "B": m.bc >> 8, "C": m.bc & 0xFF,
                            "E": entry_bc >> 8, "F": entry_bc & 0xFF,
                            "G": entry_f, "L": last, "l": last_after,
                            "H": m.hl >> 8, "h": m.hl & 0xFF,
                            "D": m.de >> 8, "d": m.de & 0xFF,
                            "P": (m.a + last) & 0xFF,
                            "Q": (m.a + last_after) & 0xFF,
                            "X": m.a ^ last, "U": m.a ^ last_after,
                            "Z": (m.a + last + 1) & 0xFF,
                            "W": (m.a + last_after + 1) & 0xFF,
                            "v": (entry_hl + entry_de) & 0xFF,
                            "V": (entry_hl + entry_de) >> 8,
                            "j": (entry_hl - entry_de) & 0xFF,
                            "J": (entry_hl - entry_de) >> 8,
                            "k": (entry_de - entry_hl) & 0xFF,
                            "K": (entry_de - entry_hl) >> 8,
                            "r": prefix & 0xFF, "s": prefix >> 8,
                            "y": last ^ entry_f,
                            "n": last_after ^ entry_f,
                            "b": last ^ (entry_bc >> 8),
                            "e": last ^ (entry_bc & 0xFF),
                            "t": (entry_hl + entry_bc) & 0xFF,
                            "T": (entry_hl + entry_bc) >> 8}
                    bit = bool(srcs[variant[7]] & (1 << int(variant[8])))
                    op = variant[9]
                    if variant[6:8] == "mx":
                        entry_bit = bool(entry_f & 0x20)
                        core = bool(n & 0x02)
                    else:
                        entry_bit = bool(entry_f & 0x08)
                        core = bool(n & 0x02)  # unused
                        core = bool(n & 0x08)
                    if op == "s":
                        val = bit
                    elif op == "o":
                        val = bit or entry_bit
                    elif op == "x":
                        val = bit ^ entry_bit
                    elif op == "a":
                        val = bit and entry_bit
                    elif op == "k":
                        val = entry_bit
                    elif op == "t":
                        val = True
                    else:  # c
                        val = False
                    if variant[6:8] == "mx":
                        m.f.x = val; m.f.y = bool(n & 0x08)
                    else:
                        m.f.y = val; m.f.x = bool(n & 0x02)
                elif variant.startswith("ldir_const"):
                    # ldir_const<XY>: constant F bits 5/3.
                    m.f.x = variant[10] == "1"
                    m.f.y = variant[11] == "1"
                elif variant.startswith("ldir_g"):
                    # ldir_g<S><Z><C>: S/Z from last byte ("L"), S/Z from
                    # n ("N"), or untouched ("-"); C: 0/1/- (untouched).
                    m.f.y = bool(n & 0x08); m.f.x = bool(n & 0x02)
                    if variant[6] == "L":
                        m.f.s = bool(last & 0x80)
                    elif variant[6] == "N":
                        m.f.s = bool(n & 0x80)
                    if variant[7] == "L":
                        m.f.z = last == 0
                    elif variant[7] == "N":
                        m.f.z = n == 0
                    if variant[8] == "1":
                        m.f.cy = True
                    elif variant[8] == "0":
                        m.f.cy = False
            q = 1
            continue
        return f"unhandled opcode {op:02x} at {m.pc - 1:04x}"
    return None


def crc_all(vec1, vec2, vec3, variant):
    state = {"b": 0xFF, "c": 0xFF, "d": 0xFF, "e": 0xFF}
    for out in Schedule(vec1, vec2, vec3).passes():
        m = Machine(out)
        # z80full layout: opcode area at 0x832B, .continue at 0x832F
        # (the harness Machine defaults to the z80doc 0x832F/0x8333 layout).
        m.pc = 0x832B
        for i in range(4):
            m.mem[0x832B + i] = out[i]
        err = run_area(m, variant)
        if err:
            return f"model error: {err}"
        d = bytearray(m.mem.get(0x8800 + j, 0) for j in range(16))
        d[14], d[15] = m.sp & 0xFF, m.sp >> 8
        d[0], d[1] = m.f.byte(), m.a
        d[2], d[3] = m.bc & 0xFF, m.bc >> 8
        d[4], d[5] = m.de & 0xFF, m.de >> 8
        d[6], d[7] = m.hl & 0xFF, m.hl >> 8
        d[8], d[9] = m.ix & 0xFF, m.ix >> 8
        d[10], d[11] = m.iy & 0xFF, m.iy >> 8
        for v in d:
            idx = (v ^ state["e"]) & 0xFF
            t = CRC_TABLE[idx]
            state["e"] = (t & 0xFF) ^ state["d"]
            state["d"] = (t >> 8) & 0xFF ^ state["c"]
            state["c"] = (t >> 16) & 0xFF ^ state["b"]
            state["b"] = (t >> 24) & 0xFF
    return (state["b"] << 24) | (state["c"] << 16) | (state["d"] << 8) | state["e"]


def main():
    variants = sys.argv[1:] or ["current"]
    ok = True
    for variant in variants:
        print(f"== variant {variant}")
        for num, (name, v1, v2, v3, want) in sorted(TESTS.items()):
            got = crc_all(v1, v2, v3, variant)
            mark = "OK " if got == want else "BAD"
            if got != want:
                ok = False
            print(f"  {num:3d} {name:14s} got {got} want {want:08x} {mark}")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
