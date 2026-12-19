#!/usr/bin/env python3
"""Decode a captured terminal stream back to pixels and diff against the
headless screenshot — the transmitted picture equals the headless picture.

usage: graphics_decode.py CAPTURE HEADLESS.png

Two emitters are recognised in the raw capture:
  - kitty's APC graphics control (`ESC_G` ... `ESC\\`): the payload after
    `;` is base64 of a PNG file path (the file-transfer action, t=f) — the
    file is read back with the independent png.py reader and compared;
  - a sixel DCS (`ESC P q` ... `ESC \\`): the VT3xx stream is decoded from
    its colour registers (`#n;2;r;g;b`), sixel chars (bit 0 = top pixel),
    `!N` RLE, `$` CR and `-` band feed back to an RGB image, downscaled by
    the emitter's integer letterbox factor and compared.

Exit 0 when at least one decoded frame equals the headless picture, 1 when
none does (or the stream carries no graphics), 2 on a usage/read error.
"""
import base64
import re
import sys

sys.path.insert(0, __file__.rsplit("/", 1)[0])
import png  # noqa: E402  — the independent reader, never project code

SP_W, SP_H = 352, 288  # the headless picture: screen + 48px border


def kitty_frames(data):
    """Yield the base64 payload of every APC graphics control."""
    for m in re.finditer(rb"\x1b_G([^;\x1b]*);([A-Za-z0-9+/=]+)\x1b\\", data):
        yield m.group(2)


def sixel_frames(data):
    """Yield the (w, h, rgb) of every sixel DCS frame that decodes."""
    for m in re.finditer(rb"\x1bPq(.*?)\x1b\\", data, re.S):
        img = decode_sixel(m.group(1))
        if img is not None:
            yield img


def _walk(body):
    """Yield the stream's events: ('reg', rgb), ('sixel', char), ('cr',),
    ('lf',). None when the body holds anything else."""
    pos = 0
    n = len(body)
    regs = {}
    while pos < n:
        c = body[pos]
        if c == 0x23:  # '#' colour register: #n;2;r;g;b (define) or #n (reselect)
            m = re.match(rb"#(\d+)(?:;2;(\d+);(\d+);(\d+))?", body[pos:])
            if not m:
                return None
            num = int(m.group(1))
            if m.group(2) is not None:
                regs[num] = (int(m.group(2)), int(m.group(3)), int(m.group(4)))
            yield ("reg", regs.get(num, (0, 0, 0)))
            pos += m.end()
        elif c == 0x21:  # '!' RLE: !N then one char repeated N times
            m = re.match(rb"!([0-9]+)", body[pos:])
            if not m:
                return None
            cnt = int(m.group(1))
            pos += m.end()
            if pos >= n or not 63 <= body[pos] <= 126:
                return None
            for _ in range(cnt):
                yield ("sixel", body[pos])
            pos += 1
        elif 63 <= c <= 126:
            yield ("sixel", c)
            pos += 1
        elif c == 0x24:  # '$' carriage return
            yield ("cr",)
            pos += 1
        elif c == 0x2D:  # '-' band feed
            yield ("lf",)
            pos += 1
        elif c == 0x0A:
            pos += 1
        else:
            return None


def decode_sixel(body):
    """One DCS q payload -> (w, h, rgb bytes) or None.

    Two passes over the same events: the first finds the geometry (the
    widest column, the deepest band), the second paints each sixel's bits
    (bit 0 = the TOP pixel, VT3xx) under the selected register's colour.
    Unpainted pixels are black — the emitter's background plane."""
    events = []
    for ev in _walk(body):
        if ev is None:
            return None
        events.append(ev)
    w = 0
    bands = 0
    x = 0
    for ev in events:
        if ev[0] == "sixel":
            x += 1
            w = max(w, x)
        elif ev[0] == "cr":
            x = 0
        elif ev[0] == "lf":
            bands += 1
            x = 0
    if w == 0 or bands == 0:
        return None
    h = (bands + 1) * 6
    img = bytearray(w * h * 3)
    cur = (0, 0, 0)
    x = 0
    band = 0
    for ev in events:
        if ev[0] == "reg":
            cur = ev[1]
        elif ev[0] == "sixel":
            val = ev[1] - 63
            for y in range(6):
                if (val >> y) & 1:
                    py = band * 6 + y
                    i = (py * w + x) * 3
                    img[i:i + 3] = bytes(cur)
            x += 1
        elif ev[0] == "cr":
            x = 0
        elif ev[0] == "lf":
            band += 1
            x = 0
    return (w, h, bytes(img))


def main(argv):
    if len(argv) != 2:
        print(__doc__)
        return 2
    cap, ref = argv
    try:
        data = open(cap, "rb").read()
        rw, rh, _, rref = png.decode(ref)
    except (OSError, ValueError) as e:
        print(f"graphics_decode: cannot read: {e}")
        return 2
    if (rw, rh) != (SP_W, SP_H):
        print(f"graphics_decode: reference is {rw}x{rh}, not {SP_W}x{SP_H}")
        return 2

    def matches(w, h, rgb):
        if w == SP_W and h == SP_H:
            return rgb == rref
        if w % SP_W == 0 and h % SP_H == 0 and w // SP_W == h // SP_H:
            k = w // SP_W
            for y in range(SP_H):
                base = (y * k) * w * 3
                for x in range(SP_W):
                    if rgb[base + x * 3:base + x * 3 + 3] != \
                       rref[(y * SP_W + x) * 3:(y * SP_W + x) * 3 + 3]:
                        return False
            return True
        return False

    kinds = []
    for payload in kitty_frames(data):
        kinds.append("kitty")
        try:
            path = base64.b64decode(payload).decode()
            w, h, _, rgb = png.decode(path)
        except (OSError, ValueError, UnicodeDecodeError):
            continue
        if matches(w, h, rgb):
            print(f"graphics_decode: OK kitty frame equals the headless picture ({w}x{h})")
            return 0
    for w, h, rgb in sixel_frames(data):
        kinds.append("sixel")
        if matches(w, h, rgb):
            print(f"graphics_decode: OK sixel frame equals the headless picture "
                  f"({w}x{h} -> {SP_W}x{SP_H})")
            return 0
    if not kinds:
        print("graphics_decode: FAIL: the capture carries no graphics frame")
        return 1
    print("graphics_decode: FAIL: no decoded frame equals the headless picture")
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))