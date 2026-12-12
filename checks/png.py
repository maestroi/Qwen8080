#!/usr/bin/env python3
"""Independent PNG reader for headless-screenshot checks (stdlib only).

Never uses this project's own code to read an image. Supports non-interlaced
8-bit PNGs (grayscale / RGB / RGBA / palette).

usage: png.py info FILE                 -> prints "WxH", exit 0, or exits 2 if unreadable
       png.py diff A B [--top N|--bottom N]  -> prints number of differing
       pixels in that region (default: whole image), exit 0 (or 2 on read error)
"""
import sys
import zlib


def decode(path):
    data = open(path, "rb").read()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError("not a PNG file")
    pos = 8
    ihdr = None
    idat = b""
    plte = None
    while pos + 8 <= len(data):
        ln = int.from_bytes(data[pos:pos + 4], "big")
        typ = data[pos + 4:pos + 8]
        chunk = data[pos + 8:pos + 8 + ln]
        pos += 12 + ln
        if typ == b"IHDR":
            ihdr = chunk
        elif typ == b"IDAT":
            idat += chunk
        elif typ == b"PLTE":
            plte = chunk
        elif typ == b"IEND":
            break
    if ihdr is None:
        raise ValueError("no IHDR")
    w, h, depth, ctype, comp, filt, inter = (
        int.from_bytes(ihdr[0:4], "big"),
        int.from_bytes(ihdr[4:8], "big"),
        ihdr[8], ihdr[9], ihdr[10], ihdr[11], ihdr[12],
    )
    if depth != 8 or inter != 0 or filt != 0 or comp != 0:
        raise ValueError(f"unsupported PNG (depth={depth} interlace={inter})")
    nch = {0: 1, 2: 3, 3: 1, 6: 4}.get(ctype)
    if nch is None:
        raise ValueError("bad color type")
    raw = zlib.decompress(idat)
    stride = w * nch
    if len(raw) < h * (stride + 1):
        raise ValueError("truncated image data")
    out = bytearray()
    prev = bytearray(stride)
    pos = 0
    for _ in range(h):
        f = raw[pos]
        pos += 1
        line = bytearray(raw[pos:pos + stride])
        pos += stride
        if f == 1:
            for i in range(nch, stride):
                line[i] = (line[i] + line[i - nch]) & 0xFF
        elif f == 2:
            for i in range(stride):
                line[i] = (line[i] + prev[i]) & 0xFF
        elif f == 3:
            for i in range(stride):
                a = line[i - nch] if i >= nch else 0
                line[i] = (line[i] + ((a + prev[i]) >> 1)) & 0xFF
        elif f == 4:
            for i in range(stride):
                a = line[i - nch] if i >= nch else 0
                b = prev[i]
                c = prev[i - nch] if i >= nch else 0
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                pr = a if (pa <= pb and pa <= pc) else (b if pb <= pc else c)
                line[i] = (line[i] + pr) & 0xFF
        elif f != 0:
            raise ValueError(f"bad filter {f}")
        out += line
        prev = line
    if ctype == 3:  # palette -> RGB
        rgb = bytearray()
        for i in range(0, len(out), 1):
            p = out[i] * 3
            rgb += plte[p:p + 3]
        out = rgb
        nch = 3
    elif nch == 4:  # RGBA -> RGB
        out = bytearray(b for i, b in enumerate(out) if i % 4 != 3)
        nch = 3
    return w, h, nch, bytes(out)


def pixels(path):
    w, h, nch, data = decode(path)
    stride = w * nch
    return [
        [tuple(data[r * stride + c * nch: r * stride + (c + 1) * nch])
         for c in range(w)]
        for r in range(h)
    ]


def main():
    if len(sys.argv) < 3:
        print(__doc__)
        sys.exit(2)
    cmd = sys.argv[1]
    try:
        if cmd == "info":
            w, h, _, _ = decode(sys.argv[2])
            print(f"{w}x{h}")
        elif cmd == "diff":
            a, b = pixels(sys.argv[2]), pixels(sys.argv[3])
            if len(a) != len(b) or len(a[0]) != len(b[0]):
                print(f"size mismatch {len(a)}x{len(a[0])} vs {len(b)}x{len(b[0])}")
                sys.exit(1)
            h, w = len(a), len(a[0])
            top = bottom = None
            if "--top" in sys.argv:
                top = int(sys.argv[sys.argv.index("--top") + 1])
            if "--bottom" in sys.argv:
                bottom = int(sys.argv[sys.argv.index("--bottom") + 1])
            n = 0
            for y in range(h):
                if top is not None and y >= top:
                    continue
                if bottom is not None and y < h - bottom:
                    continue
                for x in range(w):
                    if a[y][x] != b[y][x]:
                        n += 1
            print(n)
        else:
            print(f"unknown command {cmd}")
            sys.exit(2)
    except Exception as e:  # unreadable/invalid image is a check failure, not a crash
        print(f"ERROR: {e}")
        sys.exit(2)


if __name__ == "__main__":
    main()
