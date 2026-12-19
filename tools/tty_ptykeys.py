#!/usr/bin/env python3
"""Drive an i8080 tty session on a pty: send keys at given times, and replay
the captured stream into cell grids at mark times (to compare the screen
before/after keys).

usage: PTYKEYS="t:hexbytes,t:hexbytes" tty_ptykeys.py SECONDS MARKS OUTFILE prog args...
  MARKS: comma-separated seconds at which the stream-so-far is replayed into
         OUTFILE.mark<k> grids (`y x glyph fg=r,g,b bg=r,g,b`, as
         tty_ptycap.py) plus OUTFILE.raw.
  PTYKEYS: comma-separated `seconds:hex` entries; the hex bytes are written
         to the pty at that wall-clock second (e.g. 6:6f for 'o').
"""
import os, pty, sys, time, select, re

secs = float(sys.argv[1])
marks = sorted(float(m) for m in sys.argv[2].split(',')) if sys.argv[2] else []
out = sys.argv[3]
cmd = sys.argv[4:]
keys = []
for entry in os.environ.get('PTYKEYS', '').split(','):
    if entry:
        t, hx = entry.split(':')
        keys.append((float(t), bytes.fromhex(hx)))

def replay(buf):
    grid = {}
    fg = bg = None
    cy = cx = 0
    i = 0
    pos_re = re.compile(rb'\x1b\[(\d+);(\d+)H')
    sgr_re = re.compile(rb'\x1b\[0;38;2;(\d+);(\d+);(\d+);48;2;(\d+);(\d+);(\d+)m')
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
    return grid

pid, fd = pty.fork()
if pid == 0:
    os.execvp(cmd[0], cmd)
buf = b''
t0 = time.time()
quit_sent = False
key_i = 0
taken = {}
while True:
    now = time.time() - t0
    if now >= secs and not quit_sent:
        os.write(fd, b'\x1d')  # Ctrl-]
        quit_sent = True
    while key_i < len(keys) and now >= keys[key_i][0]:
        os.write(fd, keys[key_i][1])
        key_i += 1
    r, _, _ = select.select([fd], [], [], 0.05)
    if r:
        try:
            d = os.read(fd, 65536)
        except OSError:
            break
        if not d:
            break
        buf += d
    for m in marks:
        k = marks.index(m)
        if k not in taken and now >= m:
            taken[k] = len(buf)
    if not r and now > secs + 10:
        break
with open(out + '.raw', 'wb') as f:
    f.write(buf)
for k, off in sorted(taken.items()):
    grid = replay(buf[:off])
    with open(f'{out}.mark{k}', 'w') as f:
        for (y, x), (c, fg, bg) in sorted(grid.items()):
            f.write(f'{y} {x} {c!r} fg={fg} bg={bg}\n')
    print(f'mark{k}: {len(grid)} cells @ byte {off}')