#!/usr/bin/env python3
"""Schedule model for Patrik Rak's z80test harness (idea.asm).

Reproduces the harness's pass schedule from the fixture's vec bytes:
the `.loop` combine (vector ^ counter ^ shifter[+1]), the multibyte
`.countloop` (dec-and-mask, zero bytes reloaded from countmask), and
the `.maskptr`/`.valptr` shifter step (idea.asm:209-242). Used to
diff the schedule against an emulator's per-pass combine outputs
(tools/z80sched089.py covers test 089's first five passes only).

Usage:
    python3 tools/z80harness.py <z80doc.tap> .selftest
        Print the SELF TEST doc CRC computed by the schedule+opcode
        model (expected 48e530ef).
    python3 tools/z80harness.py --sched 089 <dumpfile>
        Print the combine output (16 data bytes) for each pass of
        test 089, to diff against an emulator dump of data[0x8800]
        at .continue entry.
"""
import re
import sys

# vec lines from tests.asm (op1..op4, f, a, bc, de, hl, ix, iy, mem, sp).
VECS = {
    # .selftest: opcode 00 00 00 00 (NOPs), mem=0x1234
    0: (
        bytes.fromhex("00000000 ff aa cc bb ee dd 11 44 88 dd 77 fd 34 12 00 c0"),
        bytes.fromhex("00000000 20 00 0000 0000 0000 0000 0000 0000 0000 0000"),
        bytes.fromhex("00000000 08 00 0000 0000 0000 0000 0000 0000 0000 0000"),
    ),
    # .ldir_nop (089): de=self+1 = 0x8330, hl=mem = 0x880c
    89: (
        bytes.fromhex("edb00000 ff aa 0000 30 83 0c 88 88 dd 77 fd 00 00 00 c0"),
        bytes.fromhex("00000000 00 09 0100 0000 0000 0000 0000 0900 0000"),
        bytes.fromhex("00000000 ff f6 feff 0000 0000 0000 0000 0000 0000"),
    ),
}


class Schedule:
    def __init__(self, vec1: bytes, vec2: bytes, vec3: bytes):
        self.vector = bytearray(vec1)
        self.counter = bytearray(vec2)
        # idea.asm `.copy` pushes/pops HL, so the second and third
        # init copies both read vec2: countmask == vec2.
        self.countmask = bytearray(vec2)
        self.shifter = bytearray(21)  # shifter[1..20] cleared by .clear
        self.shiftmask = bytearray(21)
        self.shiftmask[0] = 0
        self.shiftmask[1:] = vec3
        self.shift_k = 0  # .maskptr/.valptr pointer into shifter/shiftmask

    def combine(self) -> bytes:
        return bytes(self.vector[i] ^ self.counter[i] ^ self.shifter[i + 1]
                     for i in range(20))

    def countloop(self) -> bool:
        """True -> another pass; False -> fall through to shifter step."""
        l = e = 0
        for _ in range(20):
            a = self.counter[e]
            if a == 0:
                self.counter[e] = self.countmask[l]
                l += 1
                e += 1
                continue
            self.counter[e] = ((a - 1) & 0xFF) & self.countmask[l]
            return True
        return False

    def shifter_step(self) -> bool:
        """idea.asm .maskptr/.valptr. True -> another pass, False -> exit."""
        k = self.shift_k
        a = self.shifter[k]
        a = ((a + a) & 0xFF)
        a = (-a) & 0xFF
        a = (a + self.shiftmask[k]) & 0xFF
        a ^= self.shiftmask[k]
        a &= self.shiftmask[k]
        self.shifter[k] = a
        if a != 0:
            return True
        while True:
            k += 1
            if k == 21:  # de reached shiftend (shiftmask base)
                return False
            a = self.shiftmask[k]
            a = ((a - 1) & 0xFF) ^ self.shiftmask[k]
            a &= self.shiftmask[k]
            if a != 0:
                self.shifter[k] = a
                self.shift_k = k
                return True

    def passes(self):
        while True:
            out = self.combine()
            # Halt-skip (.loop): first byte 0x76, or second byte 0x76
            # after a DD/FD prefix. 089/SELF TEST never hit it; if hit,
            # the pass is skipped (no capture) but countloop still runs.
            if out[0] == 0x76 or (out[1] == 0x76 and (out[0] & 0xDF) == 0xDD):
                if not self.countloop():
                    if not self.shifter_step():
                        return
                continue
            yield out
            if self.countloop():
                continue
            if not self.shifter_step():
                return


def data_of(out: bytes) -> bytes:
    """The 16 data bytes (f,a,bc,de,hl,ix,iy,mem,sp) of a combine."""
    return out[4:]


# --- Opcode-area execution model -------------------------------------------
# Mirrors i8080-core's ED semantics, including the LDIR/LDDR PC-2
# re-fetch (the re-fetch sees the copy's own overwrite of the
# prefix/sub-opcode bytes). Used to predict the .continue entry state
# for each harness pass and diff it against an emulator dump.


class Flags:
    def __init__(self, f: int):
        self.s = bool(f & 0x80); self.z = bool(f & 0x40)
        self.x = bool(f & 0x20); self.ac = bool(f & 0x10)
        self.y = bool(f & 0x08); self.p = bool(f & 0x04)
        self.n = bool(f & 0x02); self.cy = bool(f & 0x01)

    def szp(self, r: int):
        self.s = bool(r & 0x80); self.z = r == 0
        self.p = bin(r).count("1") % 2 == 0
        self.x = bool(r & 0x08); self.y = bool(r & 0x20)

    def byte(self) -> int:
        return ((self.s << 7) | (self.z << 6) | (self.x << 5)
                | (self.ac << 4) | (self.y << 3) | (self.p << 2)
                | (self.n << 1) | self.cy)


class Machine:
    """Sparse memory (default 0) + Z80 registers for the opcode area."""

    def __init__(self, out: bytes):
        self.mem: dict[int, int] = {}
        data = out[4:]
        self.a, self.f, self.bc, self.de, self.hl = (
            data[1], Flags(data[0]),
            data[2] | data[3] << 8, data[4] | data[5] << 8,
            data[6] | data[7] << 8)
        self.ix = data[8] | data[9] << 8
        self.iy = data[10] | data[11] << 8
        self.sp = data[14] | data[15] << 8
        self.i = self.r = 0xA9  # test init: ld i,0xa9 / ld r,0xa9
        self.iff2 = True        # test init: or a / ex af,af (IFF2 from or a)
        self.pc = 0x832F
        for i, v in enumerate(data):
            self.mem[0x8800 + i] = v
        self.mem[0x8810] = 0x03  # .jump stub: inc bc / jp test.continue
        self.mem[0x8811] = 0xC3
        self.mem[0x8812] = 0x33
        self.mem[0x8813] = 0x83
        # The .opcode area itself: combine wrote out[0..4] here.
        for i in range(4):
            self.mem[0x832F + i] = out[i]

    def read(self, a: int) -> int:
        return self.mem.get(a & 0xFFFF, 0)

    def write(self, a: int, v: int):
        if a >= 0x4000:  # ROM writes ignored
            self.mem[a & 0xFFFF] = v & 0xFF

    def b(self): return self.bc >> 8
    def c(self): return self.bc & 0xFF

    def state(self) -> str:
        return (f"a={self.a:02x} f={self.f.byte():02x} bc={self.bc:04x} "
                f"de={self.de:04x} hl={self.hl:04x} ix={self.ix:04x} "
                f"iy={self.iy:04x} sp={self.sp:04x}")

    def run_opcode_area(self) -> str | None:
        """Execute from 0x832f to 0x8333. Returns an unhandled-opcode
        report, or None if control reached .continue normally."""
        guard = 0
        while self.pc != 0x8333:
            guard += 1
            if guard > 10000:
                return f"guard: pc={self.pc:04x} {self.state()}"
            op = self.read(self.pc)
            self.pc = (self.pc + 1) & 0xFFFF
            if op == 0x00:
                continue
            if op == 0xED:
                err = self.ed()
                if err:
                    return err
                continue
            return f"unhandled opcode {op:02x} at pc={self.pc - 1:04x}"
        return None

    def ed(self) -> str | None:
        prefix = self.pc - 1
        sub = self.read(self.pc)
        self.pc = (self.pc + 1) & 0xFFFF
        if sub in (0x09, 0x19, 0x29, 0x39):  # ADD HL,rr
            if getattr(self, "variant", "base") == "add_entry_bc" and sub == 0x09 \
                    and hasattr(self, "_entry_bc"):
                src = self._entry_bc
            else:
                src = (self.bc, self.de, self.hl, self.sp)[(sub >> 4) & 3]
            s32 = self.hl + src
            v = getattr(self, "variant", "base")
            if v == "add_h_bit3":
                self.f.ac = (self.hl & 0xF) + (src & 0xF) > 0xF
            elif v == "add_c_bit11":
                self.f.ac = (self.hl & 0xFFF) + (src & 0xFFF) > 0xFFF
                self.f.cy = (self.hl & 0xFFF) + (src & 0xFFF) > 0xFFF
            else:
                self.f.ac = (self.hl & 0xFFF) + (src & 0xFFF) > 0xFFF
                self.f.cy = s32 > 0xFFFF
            if v == "add_n1":
                self.f.n = True
            else:
                self.f.n = False
            self.hl = s32 & 0xFFFF
            hi = self.hl >> 8
            self.f.x = bool(hi & 0x08); self.f.y = bool(hi & 0x20)
            return None
        if sub in (0xA0, 0xA8, 0xB0, 0xB8):  # block moves
            return self.block_move(sub, prefix)
        if sub in (0xA1, 0xA9, 0xB1, 0xB9):  # CPI/CPD (+repeat)
            return self.cpi(sub)
        if sub in (0x44, 0x4C, 0x54, 0x5C, 0x64, 0x6C, 0x74, 0x7C):  # NEG
            a = self.a
            r = (-a) & 0xFF
            self.a = r
            self.f.ac = bool(a & 0x0F); self.f.cy = a != 0
            self.f.szp(r); self.f.p = a == 0x80; self.f.n = True
            return None
        if sub in (0x47, 0x4F):  # LD I,A / LD R,A
            self.i = self.a
            return None
        if sub in (0x57, 0x5F):  # LD A,I / LD A,R
            self.a = self.i
            self.f.szp(self.a); self.f.ac = False
            self.f.p = self.iff2; self.f.n = False
            return None
        if sub in (0x45, 0x4D, 0x55, 0x5D, 0x65, 0x6D, 0x75, 0x7D):  # RETN family
            self.pc = self.read(self.sp) | self.read(self.sp + 1) << 8
            self.sp = (self.sp + 2) & 0xFFFF
            return None
        if sub in (0x46, 0x56, 0x5E):  # IM
            return None
        if sub in (0x53, 0x5B, 0x63, 0x6B, 0x73, 0x7B):  # LD (nn),A
            nn = self.read(self.pc) | self.read(self.pc + 1) << 8
            self.pc = (self.pc + 2) & 0xFFFF
            self.write(nn, self.a)
            return None
        if sub in (0xA2, 0xAA, 0xB2, 0xBA, 0xA3, 0xAB, 0xB3, 0xBB):
            return self.block_io(sub)
        if 0x40 <= sub <= 0x78 and sub != 0x76:  # IN r,(C)
            port = self.bc
            v = 0xFF if port & 1 else 0xBF
            # register write: sub&7: 0=B 1=C 2=D 3=E 4=H 5=L 6=(HL) 7=A
            r = sub & 7
            if r == 0:
                self.bc = (v << 8) | self.c
            elif r == 2:
                self.de = (v << 8) | (self.de & 0xFF)
            elif r == 3:
                self.de = (self.de & 0xFF00) | v
            elif r == 4:
                self.hl = (v << 8) | (self.hl & 0xFF)
            elif r == 5:
                self.hl = (self.hl & 0xFF00) | v
            elif r == 6:
                self.write(self.hl, v)
            elif r == 7:
                self.a = v
            self.f.szp(v); self.f.ac = False; self.f.n = False
            return None
        if 0x80 <= sub <= 0xB8 and sub != 0x76:  # OUT (C),r: no flags
            return None
        return None  # undefined ED sub-opcode: no-op

    def _reg(self, r: int) -> int:
        return (self.b(), self.c, self.de >> 8, self.de & 0xFF,
                self.hl >> 8, self.hl & 0xFF, self.read(self.hl), self.a)[r]

    def _block_io_flags(self, b_new: int, tmp2: int, tmp: int):
        # Mirrors i8080-core block_io_flags (CPCWiki formulas).
        self.f.z = b_new == 0
        self.f.s = bool(b_new & 0x80)
        self.f.p = bin((tmp2 & 7) ^ b_new).count("1") % 2 == 0
        self.f.ac = tmp2 > 255
        self.f.cy = tmp2 > 255
        self.f.n = bool(tmp & 0x80)
        self.f.x = bool(b_new & 0x08); self.f.y = bool(b_new & 0x20)

    def _block_io_repeat_correction(self, b_new: int, tmp: int):
        # Mirrors i8080-core block_io_repeat_correction (X/Y from the
        # frozen prefix PC, then the PV/H correction).
        self.f.x = bool((self.pc >> 11) & 1)
        self.f.y = bool((self.pc >> 13) & 1)
        if self.f.cy:
            if tmp & 0x80:
                self.f.p ^= bin((b_new - 1) & 7).count("1") % 2 == 1
                self.f.ac = (b_new & 0x0F) == 0
            else:
                self.f.p ^= bin((b_new + 1) & 7).count("1") % 2 == 1
                self.f.ac = (b_new & 0x0F) == 0x0F
        else:
            self.f.p ^= bin(b_new & 7).count("1") % 2 == 1

    def block_io(self, sub: int) -> str | None:
        dec = bool(sub & 0x08); repeat = sub >= 0xB2
        step = 0xFFFF if dec else 1
        prefix = self.pc - 2
        if sub in (0xA2, 0xAA, 0xB2, 0xBA):  # INI/IND
            bc = self.bc
            tmp = 0xFF if bc & 1 else 0xBF
            self.write(self.hl, tmp)
            self.hl = (self.hl + step) & 0xFFFF
            b_new = (self.b() - 1) & 0xFF
            self.bc = (b_new << 8) | self.c
            c1 = (self.c - 1) & 0xFF if dec else (self.c + 1) & 0xFF
            self._block_io_flags(b_new, tmp + c1, tmp)
            if repeat and b_new != 0:
                self.pc = prefix
                self._block_io_repeat_correction(b_new, tmp)
        else:  # OUTI/OUTD: B-- first, then (HL) out
            b_new = (self.b() - 1) & 0xFF
            self.bc = (b_new << 8) | self.c
            tmp = self.read(self.hl)
            self.hl = (self.hl + step) & 0xFFFF
            self._block_io_flags(b_new, tmp + (self.hl & 0xFF), tmp)
            if repeat and b_new != 0:
                self.pc = prefix
                self._block_io_repeat_correction(b_new, tmp)
        return None

    def cpi(self, sub: int) -> str | None:
        dec = bool(sub & 0x08); repeat = sub >= 0xB1
        step = 0xFFFF if dec else 1
        while True:
            m = self.read(self.hl)
            r = (self.a - m) & 0xFF
            self.f.szp(r)
            self.f.ac = (self.a & 0xF) < (m & 0xF)
            self.f.n = True
            s = (r - (1 if self.f.ac else 0)) & 0xFF
            self.f.x = bool(s & 0x08); self.f.y = bool(s & 0x02)
            self.hl = (self.hl + step) & 0xFFFF
            self.bc = (self.bc - 1) & 0xFFFF
            self.f.p = self.bc != 0
            if not repeat or self.bc == 0 or self.f.z:
                break
        return None

    def block_move(self, sub: int, prefix: int) -> str | None:
        dec = bool(sub & 0x08)
        step = 0xFFFF if dec else 1
        guard = 0
        first = True
        while True:
            if first:
                self._entry_bc = self.bc
                self._entry_hl = self.hl
                first = False
            v = self.read(self.hl)
            self.write(self.de, v)
            self.hl = (self.hl + step) & 0xFFFF
            self.de = (self.de + step) & 0xFFFF
            self.bc = (self.bc - 1) & 0xFFFF
            n = (self.a + v) & 0xFF
            self.f.x = bool(n & 0x08); self.f.y = bool(n & 0x02)
            vnt = getattr(self, "variant", "base")
            self.f.ac = vnt == "ldi_h1"
            self.f.p = (self._entry_bc != 0) if vnt == "p_entry" else (self.bc != 0 or vnt == "ldi_p1")
            self.f.n = vnt == "ldi_n1"
            if sub < 0xB0 or self.bc == 0 or vnt == "no_transform":
                return None
            if vnt == "sub_from_stepped":
                self.write(prefix + 1, self.read(self.hl))
            if self.read(prefix) != 0xED or self.read(prefix + 1) != sub:
                self.pc = prefix
                return None
            guard += 1
            if guard > 70000:
                return "block_move guard"


CRC_TABLE = []
for _n in range(256):
    _c = _n
    for _ in range(8):
        _c = (_c >> 1) ^ 0xEDB88320 if _c & 1 else _c >> 1
    CRC_TABLE.append(_c)


def crc_mode(test: int) -> int:
    vec1, vec2, vec3 = VECS[test]
    # The CRC accumulator is held in the exx (alternate) BC/DE across
    # passes; .continue's loop starts from the current accumulator,
    # so the fold threads the state explicitly from 0xffff.
    state = {"b": 0xFF, "c": 0xFF, "d": 0xFF, "e": 0xFF}
    for i, out in enumerate(Schedule(vec1, vec2, vec3).passes()):
        m = Machine(out)
        err = m.run_opcode_area()
        if err:
            print(f"pass {i}: model error: {err}")
            return 1
        d = bytearray(m.mem.get(0x8800 + j, 0) for j in range(16))
        d[14], d[15] = m.sp & 0xFF, m.sp >> 8
        d[0], d[1] = m.f.byte(), m.a
        d[2], d[3] = m.bc & 0xFF, m.bc >> 8
        d[4], d[5] = m.de & 0xFF, m.de >> 8
        d[6], d[7] = m.hl & 0xFF, m.hl >> 8
        d[8], d[9] = m.ix & 0xFF, m.ix >> 8
        d[10], d[11] = m.iy & 0xFF, m.iy >> 8
        d[0] &= 0xD7
        for v in d:
            idx = (v ^ state["e"]) & 0xFF
            t = CRC_TABLE[idx]
            state["e"] = (t & 0xFF) ^ state["d"]
            state["d"] = (t >> 8) & 0xFF ^ state["c"]
            state["c"] = (t >> 16) & 0xFF ^ state["b"]
            state["b"] = (t >> 24) & 0xFF
    got = (state["b"] << 24) | (state["c"] << 16) | (state["d"] << 8) | state["e"]
    print(f"test {test}: model CRC {got:08x}")
    return 0


def exec_diff(test: int, dumpfile: str) -> int:
    """Compare the execution model's .continue entry state against an
    emulator WT2 dump (first 960 data[8800] lines = this test's passes)."""
    vec1, vec2, vec3 = VECS[test]
    emu = []
    for ln in open(dumpfile):
        m = re.search(
            r"a=([0-9a-f]{2}) f=([0-9a-f]{2}) bc=([0-9a-f]{4}) de=([0-9a-f]{4}) "
            r"hl=([0-9a-f]{4}) ix=([0-9a-f]{4}) iy=([0-9a-f]{4}) sp=([0-9a-f]{4})", ln)
        if m:
            emu.append(" ".join(m.groups()))
    bad = 0
    for i, out in enumerate(Schedule(vec1, vec2, vec3).passes()):
        if i >= len(emu):
            print(f"pass {i}: no emulator dump line"); return 1
        m = Machine(out)
        err = m.run_opcode_area()
        want = emu[i]
        got = (f"{m.a:02x} {m.f.byte():02x} {m.bc:04x} {m.de:04x} "
               f"{m.hl:04x} {m.ix:04x} {m.iy:04x} {m.sp:04x}")
        if err:
            print(f"pass {i}: model error: {err} (emu {want})")
            return 1
        if got != want:
            if bad < 12:
                print(f"pass {i}: emu {want}  model {got}")
            bad += 1
    print(f"test {test}: {len(emu)} dump lines, mismatches {bad}")
    return 1 if bad else 0


def main() -> int:
    if len(sys.argv) >= 2 and sys.argv[1] == "--sched":
        test = int(sys.argv[2])
        vec1, vec2, vec3 = VECS[test]
        for i, out in enumerate(Schedule(vec1, vec2, vec3).passes()):
            print(i, data_of(out).hex(" "))
        return 0
    if len(sys.argv) >= 4 and sys.argv[1] == "--exec":
        return exec_diff(int(sys.argv[2]), sys.argv[3])
    if len(sys.argv) >= 3 and sys.argv[1] == "--crc":
        return crc_mode(int(sys.argv[2]))
    print("usage: z80harness.py --sched <test#> | --exec <test#> <dumpfile> | --crc <test#>",
          file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main())
