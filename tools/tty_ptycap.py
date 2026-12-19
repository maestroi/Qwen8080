#!/usr/bin/env python3
"""Run an i8080 terminal session on a pty for N seconds, capture the raw
stream, replay it into the final 64x24 cell grid: per cell the block glyph and
the exact fg/bg RGB (truecolor 38;2/48;2 SGR, as the tty emits). Writes
OUT (grid lines `y x glyph fg=r,g,b bg=r,g,b`) and OUT.raw (the stream).
usage: tty_ptycap.py SECONDS OUTFILE prog args..."""
import os, pty, sys, time, select, re

secs = float(sys.argv[1]); out = sys.argv[2]; cmd = sys.argv[3:]
pid, fd = pty.fork()
if pid == 0:
    os.execvp(cmd[0], cmd)
buf = b''
t0 = time.time()
sent = False
while True:
    now = time.time() - t0
    if now >= secs and not sent:
        os.write(fd, b'\x1d')  # Ctrl-]
        sent = True
    r, _, _ = select.select([fd], [], [], 0.1)
    if r:
        try:
            d = os.read(fd, 65536)
        except OSError:
            break
        if not d:
            break
        buf += d
    else:
        if now > secs + 10:
            break
with open(out + '.raw', 'wb') as f:
    f.write(buf)

grid = {}
fg = None; bg = None
cy = cx = 0
i = 0
pos_re = re.compile(rb'\x1b\[(\d+);(\d+)H')
sgr_re = re.compile(rb'\x1b\[0;38;2;(\d+);(\d+);(\d+);48;2;(\d+);(\d+);(\d+)m')
legacy_re = re.compile(rb'\x1b\[0;(\d+);(\d+)m')
while i < len(buf):
    if buf[i:i+1] == b'\x1b':
        m = pos_re.match(buf, i)
        if m:
            cy = int(m.group(1)) - 1; cx = int(m.group(2)) - 1; i = m.end(); continue
        m = sgr_re.match(buf, i)
        if m:
            fg = tuple(int(g) for g in m.group(1, 2, 3))
            bg = tuple(int(g) for g in m.group(4, 5, 6))
            i = m.end(); continue
        m = legacy_re.match(buf, i)
        if m:  # older 16-colour SGR: keep the code for legacy grids
            fg = int(m.group(1)); bg = int(m.group(2)); i = m.end(); continue
        if buf[i:i+3] == b'\x1b[2J':
            grid = {}; i += 3; continue
        if buf[i:i+2] == b'\x1b[H':
            cy = cx = 0; i += 2; continue
        i += 1; continue
    c = None; n = 0
    for k in (1, 2, 3, 4):
        try:
            c = buf[i:i+k].decode('utf-8'); n = k; break
        except UnicodeDecodeError:
            continue
    if c is None:
        i += 1; continue
    grid[(cy, cx)] = (c, fg, bg)
    cx += 1
    i += n
with open(out, 'w') as f:
    for (y, x), (c, f_, b_) in sorted(grid.items()):
        f.write(f'{y} {x} {c!r} fg={f_} bg={b_}\n')
print(f'cells: {len(grid)}; bytes: {len(buf)}')