#!/usr/bin/env python3
"""Cell-diff a tty_ptycap grid (glyph + truecolor fg/bg) against headless
screenshot PNGs: per cell, the glyph's quadrant mask says which 2x4 px are
ink, the rest paper; compare against the PNG's pixels. Prints mismatched px
per shot (0 = the capture IS that frame's picture, colours included).
usage: tty_cellcmp.py GRID.png...  (GRID = tty_ptycap OUT; shots = paths)"""
import os
import sys
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'checks'))
import png as pngmod

GLYPH = {' ':0,'\u2598':1,'\u259d':2,'\u2596':4,'\u2597':8,'\u2580':3,'\u2584':12,'\u258c':5,'\u2590':10,'\u2588':15,'\u259a':9,'\u259e':6,'\u259b':7,'\u259c':11,'\u2599':13,'\u259f':14}

def load_grid(path):
    grid = {}
    for line in open(path):
        y, x, rest = line.split(' ', 2)
        g = eval(rest.split(' fg=')[0])
        fg, bg = rest.split(' fg=')[1].split(' bg=')
        fg = eval(fg); bg = eval(bg)
        grid[(int(y), int(x))] = (g, fg, bg)
    return grid

def mismatches(grid, png_path):
    w, h, n, d = pngmod.decode(png_path)
    mism = 0
    for (cy, cx), (g, ink, paper) in grid.items():
        if cy > 23 or cx > 63 or not isinstance(ink, tuple):
            continue  # stray bytes outside the 64x24 picture
        mask = GLYPH.get(g)
        if mask is None:
            continue
        for dy in range(8):
            for dx in range(4):
                q = (1 if dx < 2 else 2) if dy < 4 else (4 if dx < 2 else 8)
                want = ink if (mask & q) else paper
                x = 48 + cx*4 + dx; y = 48 + cy*8 + dy
                i = (y*w + x)*3
                if tuple(d[i:i+3]) != want:
                    mism += 1
    return mism

if __name__ == '__main__':
    grid = load_grid(sys.argv[1])
    for shot in sys.argv[2:]:
        print(f'{shot}: mismatched px {mismatches(grid, shot)}/49152')