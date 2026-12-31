"""A grid of characters and roles, and braille dots on it, for the scenes drawn cell by cell
(scenes_windmill, scenes_liftoff, scenes_temple). `as_layer` hands a finished frame to build.py."""
import math
import numpy as np
from lib import Layer

FRAMES = 40
TAU = 2 * math.pi
BITS = [[0x01, 0x08], [0x02, 0x10], [0x04, 0x20], [0x40, 0x80]]


class G:
    def __init__(s, w, h):
        s.w, s.h = w, h
        s.c = [[' '] * w for _ in range(h)]
        s.r = [['.'] * w for _ in range(h)]

    def put(s, x, y, text, role):
        for i, ch in enumerate(text):
            if ch != ' ' and 0 <= x + i < s.w and 0 <= y < s.h:
                s.c[y][x + i], s.r[y][x + i] = ch, role

    def under(s, x, y, text, role):
        """only into empty cells"""
        for i, ch in enumerate(text):
            if ch != ' ' and s.free(x + i, y):
                s.put(x + i, y, ch, role)

    def clear(s, x, y, n=1):
        for i in range(n):
            if 0 <= x + i < s.w and 0 <= y < s.h:
                s.c[y][x + i], s.r[y][x + i] = ' ', '.'

    def free(s, x, y):
        return 0 <= x < s.w and 0 <= y < s.h and s.c[y][x] == ' '

    def braille(s, dots, role, over=0):
        """a cell that holds another character gives way only to `over` dots or more"""
        cells = {}
        for x, y in dots:
            if 0 <= x < 2 * s.w and 0 <= y < 4 * s.h:
                k = (x // 2, y // 4)
                cells[k] = cells.get(k, 0) | BITS[y % 4][x % 2]
        for (x, y), m in cells.items():
            if s.c[y][x] == ' ' or bin(m).count('1') >= over:
                s.c[y][x], s.r[y][x] = chr(0x2800 + m), role

    def layer(s):
        out = Layer(s.w, s.h)
        out.ch = np.array(s.c, dtype="<U1")
        out.role = np.array(s.r, dtype="<U1")
        return out


def wave(f, k=1, phase=0.0):
    """-1..1, `k` whole turns in one loop, so it has no seam"""
    return math.sin(TAU * k * f / FRAMES + phase)


def moving(draw):
    """a frame function `draw(f)` that returns a G, as the `fn(W, H, f)` that build.live wants"""
    return lambda W, H, f: draw(f).layer()
