"""helpers for the ten moving pieces: a quadrant bitmap for big letters, a braille dot canvas, fonts"""
import math
import numpy as np
from lib import Layer

QUAD = " ▘▝▀▖▌▞▛▗▚▐▜▄▙▟█"


def lcg(*k):
    n = 2166136261
    for v in k:
        n = ((n ^ (int(v) & 0xFFFFFFFF)) * 16777619) & 0xFFFFFFFF
        n ^= n >> 13
    return ((n * 1274126177) & 0xFFFFFFFF) >> 8


def pick(s, *k):
    return s[lcg(*k) % len(s)]


# ---------- quadrant bitmap (2 x 2 sub-pixels a cell) ----------
class Bits:
    def __init__(self, W, H):
        self.W, self.H = W, H
        self.a = np.full((2 * H, 2 * W), "", dtype="<U1")

    def px(self, x, y, role):
        if 0 <= x < 2 * self.W and 0 <= y < 2 * self.H:
            self.a[y, x] = role

    def glyph(self, rows, x, y, role):
        """a font glyph: one font pixel is two sub-pixels wide and one high (square on screen)"""
        for j, row in enumerate(rows):
            for i, c in enumerate(row):
                if c == "#":
                    r = role(x + 2 * i, y + j) if callable(role) else role
                    self.px(x + 2 * i, y + j, r)
                    self.px(x + 2 * i + 1, y + j, r)

    def onto(self, L):
        for y in range(self.H):
            for x in range(self.W):
                q = [self.a[2 * y, 2 * x], self.a[2 * y, 2 * x + 1], self.a[2 * y + 1, 2 * x], self.a[2 * y + 1, 2 * x + 1]]
                idx = sum(1 << i for i, r in enumerate(q) if r)
                if idx:
                    L.put(x, y, QUAD[idx], next(r for r in q if r))


# ---------- braille dots (2 x 4 a cell, square on screen) ----------
class Dots:
    def __init__(self, W, H):
        self.W, self.H = W, H
        self.h, self.w = 4 * H, 2 * W
        ys, xs = np.mgrid[0:self.h, 0:self.w]
        self.X, self.Y = xs + .5, ys + .5
        self.a = np.full((self.h, self.w), "", dtype="<U1")

    def set(self, mask, role):
        self.a[mask] = role

    def erase(self, mask):
        self.a[mask] = ""

    def ell(self, cx, cy, rx, ry):
        return ((self.X - cx) / rx) ** 2 + ((self.Y - cy) / ry) ** 2 <= 1

    def seg(self, x0, y0, x1, y1, r):
        dx, dy = x1 - x0, y1 - y0
        L2 = dx * dx + dy * dy or 1e-9
        t = np.clip(((self.X - x0) * dx + (self.Y - y0) * dy) / L2, 0, 1)
        return (self.X - x0 - t * dx) ** 2 + (self.Y - y0 - t * dy) ** 2 <= r * r

    def path(self, pts, r=.75):
        m = np.zeros((self.h, self.w), bool)
        for (a, b), (c, d) in zip(pts, pts[1:]):
            m |= self.seg(a, b, c, d, r)
        return m

    def poly(self, pts):
        inside = np.zeros((self.h, self.w), bool)
        for (x0, y0), (x1, y1) in zip(pts, pts[1:] + pts[:1]):
            if y0 == y1:
                continue
            c = ((y0 > self.Y) != (y1 > self.Y)) & (self.X < (x1 - x0) * (self.Y - y0) / (y1 - y0) + x0)
            inside ^= c
        return inside

    @staticmethod
    def rim(m):
        """the outline of a shape, one dot wide"""
        p = np.pad(m, 1)
        inner = p[:-2, 1:-1] & p[2:, 1:-1] & p[1:-1, :-2] & p[1:-1, 2:]
        return m & ~inner

    def shape(self, m, role):
        """an outlined shape that hides what is behind it"""
        self.erase(m)
        self.set(self.rim(m), role)

    def dot(self, x, y, role):
        x, y = int(round(x - .5)), int(round(y - .5))
        if 0 <= x < self.w and 0 <= y < self.h:
            self.a[y, x] = role

    def onto(self, L):
        BIT = ((0, 0, 1), (0, 1, 2), (0, 2, 4), (1, 0, 8), (1, 1, 16), (1, 2, 32), (0, 3, 64), (1, 3, 128))
        for y in range(self.H):
            for x in range(self.W):
                bits, roles = 0, []
                for dx, dy, b in BIT:
                    r = self.a[4 * y + dy, 2 * x + dx]
                    if r:
                        bits |= b
                        roles.append(r)
                if bits:
                    L.put(x, y, chr(0x2800 + bits), max(sorted(set(roles)), key=roles.count))


# ---------- fonts ----------
def _low(*strokes):
    g = [["."] * 5 for _ in range(14)]
    for s in strokes:
        if s[0] == "v":
            for r in range(s[2], s[3] + 1):
                g[r][s[1]] = "#"
        elif s[0] == "h":
            for c in range(s[2], s[3] + 1):
                g[s[1]][c] = "#"
        else:
            for c, r in s[1:]:
                g[r][c] = "#"
    return ["".join(r) for r in g]


# lower case, 5 wide, 14 half rows: ascender from 0, x-height 3 to 10, descender to 13
LOW = {
    "t": _low(("v", 1, 1, 9), ("h", 3, 0, 3), ("h", 10, 2, 3), ("p", (4, 9))),
    "e": _low(("h", 3, 1, 3), ("v", 0, 4, 9), ("v", 4, 4, 6), ("h", 7, 1, 4), ("h", 10, 1, 4)),
    "m": _low(("v", 0, 3, 10), ("v", 2, 4, 10), ("v", 4, 4, 10), ("p", (1, 3), (3, 3))),
    "p": _low(("v", 0, 3, 13), ("h", 3, 1, 3), ("v", 4, 4, 9), ("h", 10, 1, 3)),
    "l": _low(("v", 2, 0, 9), ("h", 0, 0, 1), ("h", 10, 3, 4)),
    "b": _low(("v", 0, 0, 10), ("h", 3, 1, 3), ("v", 4, 4, 9), ("h", 10, 1, 3)),
    "a": _low(("h", 3, 1, 3), ("v", 4, 4, 10), ("h", 6, 1, 3), ("v", 0, 7, 9), ("h", 10, 1, 3)),
    "s": _low(("h", 3, 1, 4), ("v", 0, 4, 5), ("h", 6, 1, 3), ("v", 4, 7, 9), ("h", 10, 0, 3)),
    "h": _low(("v", 0, 0, 10), ("h", 3, 1, 3), ("v", 4, 4, 10)),
    "k": _low(("v", 0, 0, 10), ("p", (4, 3), (3, 4), (3, 5), (2, 6), (1, 7), (2, 7), (3, 8), (3, 9), (4, 10))),
    "w": _low(("v", 0, 3, 9), ("v", 4, 3, 9), ("v", 2, 5, 9), ("p", (1, 10), (3, 10))),
    "v": _low(("v", 0, 3, 6), ("v", 4, 3, 6), ("p", (1, 7), (1, 8), (3, 7), (3, 8), (2, 9), (2, 10))),
}

_CAPS = """
A .###. #...# #...# ##### #...# #...# #...#
B ####. #...# #...# ####. #...# #...# ####.
C .###. #...# #.... #.... #.... #...# .###.
D ####. #...# #...# #...# #...# #...# ####.
E ##### #.... #.... ####. #.... #.... #####
F ##### #.... #.... ####. #.... #.... #....
G .###. #...# #.... #.### #...# #...# .###.
H #...# #...# #...# ##### #...# #...# #...#
I ##### ..#.. ..#.. ..#.. ..#.. ..#.. #####
J ..### ...#. ...#. ...#. ...#. #..#. .##..
K #...# #..#. #.#.. ##... #.#.. #..#. #...#
L #.... #.... #.... #.... #.... #.... #####
M #...# ##.## #.#.# #.#.# #...# #...# #...#
N #...# ##..# #.#.# #..## #...# #...# #...#
O .###. #...# #...# #...# #...# #...# .###.
P ####. #...# #...# ####. #.... #.... #....
Q .###. #...# #...# #...# #.#.# #..#. .##.#
R ####. #...# #...# ####. #.#.. #..#. #...#
S .#### #.... #.... .###. ....# ....# ####.
T ##### ..#.. ..#.. ..#.. ..#.. ..#.. ..#..
U #...# #...# #...# #...# #...# #...# .###.
V #...# #...# #...# #...# #...# .#.#. ..#..
W #...# #...# #...# #.#.# #.#.# ##.## #...#
X #...# #...# .#.#. ..#.. .#.#. #...# #...#
Y #...# #...# .#.#. ..#.. ..#.. ..#.. ..#..
Z ##### ....# ...#. ..#.. .#... #.... #####
3 ####. ....# ....# .###. ....# ....# ####.
2 .###. #...# ....# ...#. ..#.. .#... #####
1 ..#.. .##.. ..#.. ..#.. ..#.. ..#.. .###.
"""
CAPS = {ln.split()[0]: ln.split()[1:] for ln in _CAPS.strip().split("\n")}

# three rows of box drawing a letter
THIN = {
    "t": ["┌┬┐", " │ ", " ┴ "], "e": ["┌─┐", "├┤ ", "└─┘"], "m": ["┌┬┐", "│││", "┴ ┴"],
    "p": ["┌─┐", "├─┘", "┴  "], "l": ["┬  ", "│  ", "┴─┘"], "b": ["┌┐ ", "├┴┐", "└─┘"],
    "a": ["┌─┐", "├─┤", "┴ ┴"], "s": ["┌─┐", "└─┐", "└─┘"], "h": ["┬ ┬", "├─┤", "┴ ┴"],
    "k": ["┬┌─", "├┴┐", "┴ ┴"], "w": ["┬ ┬", "│││", "└┴┘"], "v": ["┬ ┬", "└┐│", " └┘"],
}
