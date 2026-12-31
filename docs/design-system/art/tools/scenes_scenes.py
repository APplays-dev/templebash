"""five moving scenes; fn(W, H, f), frame 0 is the best still"""
import math
import numpy as np
from build import live
from kit import pine
from lib import Layer
from art_common import *

MS = 150
TAU = 2 * math.pi


def smooth(t):
    t = min(1, max(0, t))
    return t * t * (3 - 2 * t)


# ---------- coffee ----------
def coffee(W, H, f):
    """a cup on its saucer; three ribbons of steam rise, 40 frames"""
    L = Layer(W, H)
    D = Dots(W, H)
    small = W < 50
    cx = 30 if small else 66
    k = .5 if small else 1.0
    top = 25 if small else 42
    rx = (13 if small else 25)
    ry = 3 if small else 6
    depth = 15 if small else 30
    base = top + depth + (3 if small else 3)

    def side(s, y):  # half width of the cup at dot row y
        t = (y - top) / depth
        return rx * (1 - .34 * t ** 2.4)

    ys = np.linspace(top, top + depth, 24)
    body = [(cx - side(0, y), y) for y in ys] + [(cx + side(0, y), y) for y in ys[::-1]]
    bot = top + depth
    cup = D.poly(body) | D.ell(cx, bot, side(0, bot), ry * .8)
    # table, saucer
    if not small:
        D.set(D.seg(2, base + 11, 142, base + 11, .6), "f")
    sy = bot + (2 if small else 3)
    D.shape(D.ell(cx, sy, rx * 1.75, ry * 1.5), "t")
    D.set(D.rim(D.ell(cx, sy, rx * 1.3, ry * .95)), "d")
    # handle
    hx, hy = cx + rx + (1 if small else 2), top + depth * .38
    ring = D.ell(hx, hy, rx * .46, depth * .29) & ~D.ell(hx - 1, hy, rx * .46 - (3 if small else 5), depth * .29 - (2.5 if small else 4))
    ring &= D.X > hx - 2
    D.shape(ring, "t")
    D.shape(cup, "t")
    # a band round the cup
    for off, role in ((.46, "a"), (.64, "a")):
        y = top + depth * off
        xs = np.linspace(cx - side(0, y) + 1, cx + side(0, y) - 1, 30)
        D.set(D.path([(x, y + ry * .6 * math.sqrt(max(0, 1 - ((x - cx) / side(0, y)) ** 2))) for x in xs], .6), role)
    # shade down the right side
    sh = cup & (D.X > cx + rx * .55) & (D.Y > top + ry + 1) & ((D.X.astype(int) + D.Y.astype(int)) % 4 == 0)
    D.set(sh, "d")
    # mouth and the coffee in it
    mouth = D.ell(cx, top, rx, ry)
    D.shape(mouth, "t")
    inner = D.ell(cx, top + .7, rx - (3 if small else 4), ry - (.6 if small else 2))
    D.set(inner & (((D.X.astype(int) + D.Y.astype(int)) % 2 == 0) | small), "y")
    for i in range(0 if small else 30):  # a slow swirl of foam
        a = TAU * (f / 40) + i * (.13 if small else .08)
        D.dot(cx + math.cos(a) * rx * .5, top + .6 + math.sin(a) * max(1, ry - 3), "t")
    # steam
    rise = top - ry - (2 if small else 3)
    length = rise - (1 if small else 3)
    for n, (dx, ph, hgt) in enumerate(((-.42, .0, .8), (.02, .37, 1.0), (.46, .71, .72))):
        for i in range(int(length * hgt * 2)):
            d = i / 2  # dots above the mouth
            u = d / length
            x = cx + rx * dx + (1 + 5.5 * k * u) * math.sin(TAU * (d / (44 * k) - f / 40 + ph))
            if (d / (30 * k) - 2 * f / 40 + ph * 2.3) % 1 > .84:
                continue
            role = "t" if u < .35 else "d" if u < .7 else "f"
            D.dot(x, rise - d, role)
            if u < .5 and not small:
                D.dot(x + 1, rise - d, role)
    # beans
    for bx, by, tilt in (() if small else ((13, 76, 1), (25, 81, -1), (122, 78, -1), (133, 74, 1))):
        D.shape(D.ell(bx, by, 5.5, 3.6), "y")
        D.set(D.path([(bx - 3 * tilt, by + 2), (bx - .5, by + .3), (bx + .5, by - .3), (bx + 3 * tilt, by - 2)], .5), "y")
    D.onto(L)
    return L


# ---------- rocket ----------
ROCKET = [
    "     ╱╲     ",
    "    ╱  ╲    ",
    "   ╱    ╲   ",
    "   │ ╭╮ │   ",
    "   │ ╰╯ │   ",
    "   │════│   ",
    "   │ TB │   ",
    "  ╱│    │╲  ",
    " ╱ │    │ ╲ ",
    "╱__│____│__╲",
    "    ╲▄▄╱    ",
]
ROCKET_ROLES = [
    "     rr     ", "    r  r    ", "   r    r   ", "   t cc t   ", "   t cc t   ", "   tddddt   ",
    "   t aa t   ", "  rt    tr  ", " r t    t r ", "rddtddddtddr", "    dddd    ",
]
ROCKET_S = [" ╱╲ ", "╱  ╲", "│()│", "│  │", "╱──╲"]
ROCKET_S_ROLES = [" rr ", "r  r", "tcct", "t  t", "rddr"]


def rocket_story(s):
    """(camera rows, rocket altitude rows, flame length 0..1, smoke 0..1) at step s of 72"""
    cam = alt = flame = smoke = 0.0
    if s < 24:
        pass
    elif s < 30:
        flame, smoke = (s - 23) / 8, (s - 23) / 10
    elif s < 46:
        t = s - 30
        alt = .085 * t * t
        flame, smoke = 1, min(1, .6 + t / 20)
        cam = max(0, alt - 5)
    elif s < 60:
        t = s - 46
        cam = max(0, .085 * 16 * 16 - 5) + 2 * t
        alt = cam + 5 + math.sin(TAU * t / 14) * .8
        flame = 1
    elif s < 66:
        cam = .085 * 16 * 16 - 5 + 28
        alt = cam + 5 + (s - 59) ** 2 * .75
        flame = 1
    else:  # the camera pans down to a new rocket on the stand
        top = .085 * 16 * 16 - 5 + 28
        cam = top * (1 - smooth((s - 65) / 7))
    return cam, alt, flame, smoke


def cloud(L, puffs):
    """soft smoke from (column, row, radius) puffs: one scalloped outline in braille, speckled inside"""
    D = Dots(L.W, L.H)
    m = np.zeros((D.h, D.w), bool)
    for cx, cy, r in puffs:
        m |= D.ell(cx * 2 + 1, cy * 4 + 2, r * 2, r * 2)
    D.set(m & ((D.X.astype(int) * 374761 + D.Y.astype(int) * 668265 + (D.X * D.Y).astype(int) * 1442) % 17 == 0), "f")
    D.set(D.rim(m), "d")
    for cx, cy, r in puffs:  # a lit crown on each puff
        D.set(D.rim(D.ell(cx * 2 + 1, cy * 4 + 2, r * 2, r * 2)) & (D.Y < cy * 4 + 2 - r) & m, "t")
    M = Layer(L.W, L.H)
    D.onto(M)
    for y in range(L.H):
        for x in range(L.W):
            if m[4 * y:4 * y + 4, 2 * x:2 * x + 2].mean() >= .5:
                L.put(x, y, " ")
            if M.cover[y, x]:
                L.put(x, y, M.ch[y, x], M.role[y, x])


def rocket(W, H, f):
    L = Layer(W, H)
    small = W < 50
    N = 72
    s = (f + 35) % N
    cam, alt, flame, smoke = rocket_story(s)
    k = .55 if small else 1.0
    cam_r, alt_r = cam * k, alt * k
    ground = H - (2 if small else 3)
    gy = ground + int(round(cam_r))
    art, roles = (ROCKET_S, ROCKET_S_ROLES) if small else (ROCKET, ROCKET_ROLES)
    rw, rh = len(art[0]), len(art)
    rx = 17 if small else 30
    # stars: the sky slides as the camera moves; one whole turn a loop keeps the seam
    top = .085 * 16 * 16 - 5 + 28
    slide = cam_r * (H * 2) / (top * k)
    for i in range(16 if small else 52):
        x, y0 = lcg(i, 1) % W, lcg(i, 2) % (H * 2)
        y = int(y0 + slide * (1 if i % 3 else .5) * (1 if s < 66 or i % 3 else 1)) % (H * 2)
        if i % 3 == 0:
            y = int(y0 + round(slide / 2)) % (H * 2)
        if y < H:
            L.put(x, y, "+" if i % 11 == 0 else "." if i % 3 else "·", "t" if i % 11 == 0 else "d" if i % 3 == 0 else "f", opaque=False)
    # moon, met on the way up
    my = int(round(cam_r - top * k * .62))
    moon = [" _.._ ", "( (  )", " `--' "] if small else ["   _.---._   ", " .'  o    '. ", "/      .-.  \\", "|  o   '-'  |", "\\    .      /", " '.___o__.' "]
    if s >= 30 and s < 72:
        L.sprite(W - len(moon[0]) - (1 if small else 5), my - len(moon) // 2, moon, "y")
    # the ground, the stand and the tower
    if gy < H + rh + 4:
        for x in range(W):
            L.put(x, gy + 1, "▀", "d")
            if (x * 7) % 11 < 4:
                L.put(x, gy + 2, ".", "f")
        L.text(rx - 1, gy, "▄" * (rw + 2), "d")
        tx, th = (rx - 6, 6) if small else (rx - 9, 13)
        for j in range(th):
            L.text(tx, gy - j, "├╳┤", "d")
        L.text(tx, gy - th, "┌┬┐", "d")
        L.put(tx + 1, gy - th - 1, "●" if s < 30 and s % 8 < 4 else "○", "r")
        if s < 28:
            arm = gy - (3 if small else 7)
            L.text(tx + 3, arm, "═" * (rx - tx - 3 + (1 if small else 3)), "d")
        for px, w in (() if small else ((4, 7), (60, 9))):
            L.sprite(px, gy - 2, ["╭" + "─" * (w - 2) + "╮", "│" + " ▪" * ((w - 2) // 2) + " " * ((w - 2) % 2) + "│", "┴" * w], "f")
    # the rocket
    bottom = gy - 1 - int(round(alt_r))
    y0 = bottom - rh + 1
    if s >= 66 or bottom > -1:
        for j, row in enumerate(art):
            for i, c in enumerate(row):
                if c != " ":
                    L.put(rx + i, y0 + j, c, roles[j][i])
                elif row[:i].strip() and row[i:].strip():
                    L.put(rx + i, y0 + j, " ")
    mid = rx + rw / 2 - .5
    # exhaust trail far above the ground
    if s >= 40 and s < 66:
        for j in range(bottom + (3 if small else 7), H):
            if (j - 2 * f) % 4 < 2:
                L.put(int(mid) + (lcg(j - f, 3) % 3 - 1), j, ":" if (j - f) % 3 else "°", "f")
    # smoke on the ground
    if smoke and gy < H + 5:
        grow = smoke * (1 + max(0, s - 32) / 14)
        puffs = []
        for i, (dx, dy, r) in enumerate(((-5, 0, 4.4), (5, 0, 4.4), (-10, .2, 3.6), (10, .2, 3.6), (-15, .4, 2.6), (15, .4, 2.6), (0, .5, 3.0))):
            if i == 6 and s < 34:
                continue
            rr = r * min(1.5, grow) * (.55 if small else 1.1) + (lcg(i, f // 2) % 3) * .25
            puffs.append((mid + dx * min(1.4, grow) * k * 1.1, gy - dy - (.2 if small else 1), rr))
        cloud(L, puffs)
    elif s < 24 or s >= 70:  # vapour while it waits
        for i in range(3):
            a = (f + i * 4) % 12
            L.put(int(mid) - rw // 2 - 1 - a // 3, gy - (1 if small else 2) - a // 6, "~" if a < 6 else ".", "d")
            L.put(int(mid) + rw // 2 + 2 + a // 3, gy - (1 if small else 2) - a // 6, "~" if a < 6 else ".", "d")
    # flame
    if flame:
        n = max(1, round((3 if small else 6) * min(1, flame)))
        for j in range(n):
            y = bottom + 1 + j
            if y > gy + 1:
                break
            hw = (1.0 if small else 2.6) * (1 - j / (n + .6)) + .4 + (lcg(j, f // 1) % 3 - 1) * .35
            for x in range(int(math.floor(mid - hw)), int(math.ceil(mid + hw)) + 1):
                d = abs(x - mid) / max(.5, hw)
                if d > 1.15:
                    continue
                if d < .5:
                    L.put(x, y, "#" if j < n * .34 else "V" if j < n * .67 else ":", "y")
                elif j < n - 1:
                    L.put(x, y, "\\" if x < mid else "/", "r")
                else:
                    L.put(x, y, "'", "r")
    # the count
    label = "T-%d" % (3 - s // 8) if s < 24 else "IGNITION" if s < 30 else "LIFT OFF" if s < 48 else ""
    lx = (24 if small else 52)
    if s < 24:
        if small:
            L.text(lx, 2, label, "y")
        else:
            B = Bits(W, H)
            B.glyph(CAPS[str(3 - s // 8)], 2 * 55 + 1, 9, "y")
            B.onto(L)
            L.text(54, 9, "T - minus", "d", transparent="\0")
    elif label:
        L.text(lx if small else 54, 2 if small else 5, label, "y" if s < 30 else "a", transparent="\0")
    return L


# ---------- hourglass ----------
def hourglass(W, H, f):
    """56 frames: the sand runs for 44, then the glass turns over"""
    L = Layer(W, H)
    D = Dots(W, H)
    small = W < 50
    N, RUN = 56, 44
    s = (f + 18) % N
    cx, cy = D.w / 2, D.h / 2 - (1 if small else 1.5)
    h = 20.0 if small else 37.0
    wmax = 10.5 if small else 17.0
    neck = 1.6 if small else 2.0
    cap = 3 if small else 4
    theta = 0.0 if s < RUN else math.pi * smooth((s - RUN - 1) / 10)
    p = min(1, s / (RUN - 3)) if s < RUN else 1.0
    c, sn = math.cos(theta), math.sin(theta)
    dx, dy = D.X - cx, D.Y - cy
    u, v = dx * c + dy * sn, -dx * sn + dy * c
    av = np.abs(v)
    glassh = h - cap
    t = np.clip(av / (glassh * .68), 0, 1)
    width = neck + (wmax - neck) * (1 - np.cos(math.pi * t)) / 2
    width = np.where(av > glassh * .8, wmax - 2.5 * ((av - glassh * .8) / (glassh * .2)) ** 2, width)
    inside = (np.abs(u) <= width) & (av <= glassh)
    core = inside & (np.abs(u) <= width - 1.3) & (av <= glassh - 1)
    glass = D.rim(inside) & (av < glassh - .2)
    top, bot = core & (v < 0), core & (v >= 0)
    total = int(top.sum() * .62)
    sand = np.zeros_like(core)

    def fill(region, score, n):
        if n <= 0:
            return
        idx = np.flatnonzero(region.ravel())
        order = idx[np.argsort(-score.ravel()[idx], kind="stable")]
        sand.ravel()[order[:n]] = True

    if s < RUN:
        ramp = min(1, s / 5)
        fill(top, D.Y + .45 * ramp * np.abs(dx), int(round(total * (1 - p))))
        fill(bot, D.Y - .55 * min(1, s / 8) * np.abs(dx), int(round(total * p)))
    else:
        fill(bot, D.Y, total)
    speck = ((D.X.astype(int) * 7 + D.Y.astype(int) * 3) % 11) == 0
    D.set(sand & ~speck, "y")
    D.set(glass, "t")
    # a glint on the glass
    D.set(inside & (np.abs(u + (width - 3)) < .7) & (av > glassh * .35) & (av < glassh * .7) & ~sand, "d")
    # the stream
    if s < RUN and 0 < p < 1:
        below = np.flatnonzero(sand[int(cy) + 1:, int(cx)])
        stop = int(cy) + 1 + (below[0] if len(below) else int(glassh) - 1)
        for y in range(int(cy) - 1, stop):
            if (y - 3 * f) % 7 < 5:
                D.dot(cx + .5 - (0 if (y - f) % 3 else 1), y + .5, "y")
    # caps and posts
    post = (np.abs(np.abs(u) - (wmax + (2.5 if small else 4))) <= (.6 if small else 1.1)) & (av <= h - cap)
    D.set(post, "d")
    plate = (av > glassh + .2) & (av <= h) & (np.abs(u) <= wmax + (5 if small else 8))
    D.erase(plate)
    D.set(D.rim(plate), "a")
    D.set(plate & (np.abs(av - (glassh + h) / 2) < .6) & (np.abs(u) < wmax + 3), "a")
    # the table and the dust in the light
    if theta == 0 or theta == math.pi:
        D.set(D.seg(cx - (26 if small else 52), cy + h + 2, cx + (26 if small else 52), cy + h + 2, .55), "f")
    D.onto(L)
    for i in range(6 if small else 14):
        x, y = lcg(i, 5) % W, 1 + lcg(i, 6) % (H - 3)
        if abs(x - W / 2) > (13 if small else 25):
            ph = (f + lcg(i, 7)) % 28
            L.put(x, y, "+" if ph < 4 else "·", "d" if ph < 4 else "f", opaque=False)
    return L


# ---------- waterfall ----------
# one streak of falling water, read upwards: bright head, fading tail, a short gap
STREAK = (("┃", "t"), ("┃", "t"), ("│", "t"), ("│", "c"), ("╎", "c"), ("┆", "b"), (" ", "."), (" ", "."))


def waterfall(W, H, f):
    """40 frames: every streak falls one row a frame and repeats each 8 rows; ripples and mist come round too"""
    L = Layer(W, H)
    small = W < 50
    lip = 1 if small else 3
    foot = H - (3 if small else 5)  # the row where the water lands
    mid = W // 2
    top_half, low_half = (5, 7) if small else (7, 12)

    def half(y):
        t = (y - lip) / (foot - lip)
        return int(round(top_half + (low_half - top_half) * t ** 1.5))

    # the curtain
    for x in range(W):
        dx = x - mid
        # neighbours start at different heights so that no row of heads lines up
        off = (x * 3 + lcg(x, 31) % 2) % 8
        for y in range(lip + 1, foot):
            if abs(dx + .5) > half(y):
                continue
            ch, r = STREAK[(f - y + off) % 8]
            near_end = y <= lip + (1 if small else 2) or y >= foot - (2 if small else 3)
            if near_end:
                ch, r = ("│", "t") if ch == " " else (ch, "t")
            if abs(dx + .5) > half(y) - 1 and r == "t":
                r = "c"
            if ch != " ":
                L.put(x, y, ch, r)
    # the river and the lip
    for x in range(mid - top_half - 2, mid + top_half + 2):
        L.put(x, lip, "━" if (x - f // 2) % 5 else "─", "t")
        if not small:
            L.put(x, lip - 1, "~" if (x - f // 2) % 10 < 3 else " ", "c")
    # the cliffs: a line along the water, the top of each wall, and very little on the faces
    for side in (-1, 1):
        def edge(y):
            return mid + side * (half(y) + 2) - (side < 0)

        for y in range(lip + 1, foot + 1):
            e, prev = edge(y), edge(max(lip + 1, y - 1))
            L.put(e, y, "┃" if e == prev else ("╱" if side < 0 else "╲"), "d")
        for x in range(edge(lip + 1), W if side > 0 else -1, side):
            near = abs(x - edge(lip + 1))
            if near < (5 if small else 10):
                L.put(x, lip, "━", "t" if near < (2 if small else 5) else "d")
            else:
                L.put(x, lip, "─", "d" if near < (9 if small else 20) else "f")
    if not small:
        # broken vertical edges on the faces: (column, first row, last row, role)
        for x, y0, y1, r in ((5, 6, 11, "f"), (6, 13, 16, "f"), (15, 4, 8, "d"), (14, 10, 14, "f"),
                             (57, 4, 9, "d"), (58, 11, 16, "f"), (65, 7, 12, "f"), (66, 14, 17, "f")):
            for y in range(y0, y1 + 1):
                if lcg(x, y, 32) % 7:
                    L.put(x, y, "╵" if y == y1 else "╷" if y == y0 else "│", r)
        # light comes from the left: only the right wall is shaded
        for y in range(lip + 1, foot):
            for x in range(mid + half(y) + 4, W):
                if (x + 2 * y) % 4 == 0 and lcg(x, y, 33) % 3 == 0:
                    L.put(x, y, "·", "f", opaque=False)
        for x, hh in ((5, 3), (12, 2), (W - 8, 3)):
            pine(L, x, lip - 1, hh, "g", ":", trunk=0, hwmax=3)
    # ripples spread out from the foot, one cell every other frame
    for row, y in enumerate(range(foot + 1, H)):
        for x in range(W):
            d = int(abs(x + .5 - mid))
            q = (d - f // 2 + 4 * row) % 10
            if q < (4 if row < 2 else 3) - small and d < low_half + 6 + row * (5 if small else 9):
                L.put(x, y, "~" if row == 0 and q in (1, 2) else "─", "c" if d < low_half + 4 else "b")
    # where it lands: a bright broken line
    for x in range(mid - low_half - 2, mid + low_half + 2):
        k = (x * 3 + (f // 2) * 2) % 10
        L.put(x, foot, ("~", "°", "~", "─", "~", "o", "~", "─", "°", "~")[k], "t" if k % 3 else "c")
    # rocks, two at most
    for x, y, rows in (() if small else ((11, H - 4, ["  __/\\_", "_/      \\_"]), (W - 19, H - 3, [" _/\\__", "/      \\"]))):
        for j, row in enumerate(rows):
            a = len(row) - len(row.lstrip())
            L.clear(x + a, y + j, x + len(row) - 1, y + j)
            for i in range(a, len(row)):
                L.put(x + i, y + j, row[i], "d")
    # mist: a few dim dots low at the foot, each drifting up a row and fading
    for i in range(8 if small else 30):
        age = (f + lcg(i, 34)) % 20
        if age >= 12:
            continue
        side = -1 if i % 2 else 1
        x = mid + side * (lcg(i, 35) % (low_half + (3 if small else 8))) + (side * age // 6)
        y = foot - 1 - lcg(i, 36) % 2 - age // 6
        if 0 <= x < W and L.ch[y, x] in (" ", "╎", "┆"):
            L.put(x, y, "·" if age < 8 else ".", "d" if age < 6 else "f")
    return L


# ---------- sleeping cat ----------
def cat(W, H, f):
    """40 frames: two breaths, one flick of the tail, z letters going up"""
    L = Layer(W, H)
    D = Dots(W, H)
    small = W < 50
    br = (1 - math.cos(TAU * f / 20)) / 2  # 0 out .. 1 in
    flick = math.sin(math.pi * (f - 22) / 10) if 22 <= f < 32 else 0.0
    k = .52 if small else 1.0
    ox, oy = (1, 1) if small else (6, 0)

    def P(x, y):
        return ox + x * k, oy + y * k

    def ell(x, y, rx, ry):
        a, b = P(x, y)
        return D.ell(a, b, rx * k, ry * k)

    def poly(pts):
        return D.poly([P(x, y) for x, y in pts])

    def line(pts, role, r=.65):
        D.set(D.path([P(x, y) for x, y in pts], r if not small else .55), role)

    def arc(x, y, rx, ry, a0, a1, role, r=.65):
        line([(x + rx * math.cos(a), y + ry * math.sin(a)) for a in np.linspace(a0, a1, 16)], role, r)

    # window with the moon
    if not small:
        for a in ((104, 4, 138, 4), (138, 4, 138, 34), (138, 34, 104, 34), (104, 34, 104, 4), (121, 4, 121, 34), (104, 19, 138, 19)):
            D.set(D.seg(*a, .55), "d")
        D.set(D.seg(101, 36, 141, 36, .9), "d")
        moon = D.ell(131, 11.5, 5, 5) & ~D.ell(128.5, 10, 4.6, 4.6)
        D.set(moon, "y")
    # cushion
    cush = ell(66, 76, 58, 9) | poly([(8, 76), (124, 76), (118, 82), (14, 82)]) | ell(66, 80, 52, 6)
    D.shape(cush, "m")
    arc(66, 76, 50, 5, .25, math.pi - .25, "m", .5)
    for x, sgn in ((8, -1), (124, 1)):
        for dy in (-2, 2, 6):
            line([(x, 77), (x + 6 * sgn, 77 + dy)], "m", .5)
    # body
    rise = 4.0 * br
    body = (ell(76, 55 - rise / 2, 38, 22 + rise / 2) | ell(94, 58, 24, 19)) & (D.Y <= P(0, 75)[1])
    D.shape(body, "t")
    # stripes down the back
    for x, ln in ((64, 9), (75, 12), (86, 12), (97, 10), (106, 8)):
        yy = 55 - rise / 2 - (22 + rise / 2) * math.sqrt(max(0, 1 - ((x - 76) / 38) ** 2))
        line([(x, yy + 1), (x + 3, yy + ln * .5), (x + 3.5, yy + ln)], "y", 1.0)
    # haunch
    arc(96, 63, 17, 13, math.pi * 1.02, math.pi * 1.75, "t", .55)
    # head
    dy = -br * 1.2
    ears = poly([(28, 55 + dy), (30, 33 + dy), (44, 46 + dy)]) | poly([(50, 46 + dy), (64, 33 + dy), (66, 55 + dy)])
    head = ell(47, 60 + dy, 20, 15.5) | ears
    D.shape(head, "t")
    D.set(poly([(32.5, 47 + dy), (32.5, 38 + dy), (40, 45 + dy)]), "m")
    D.set(poly([(54, 45 + dy), (61.5, 38 + dy), (61.5, 47 + dy)]), "m")
    for x in (() if small else (41, 47, 53)):
        line([(x, 47 + dy), (x, 49 + dy + 2 * (x == 47))], "y", .7)
    # closed eyes, nose, mouth, whiskers
    for x in (39, 55):
        arc(x, 58.5 + dy, 5, 3, .15, math.pi - .15, "t", .65)
    D.set(poly([(44.5, 63.5 + dy), (49.5, 63.5 + dy), (47, 66.5 + dy)]), "r")
    arc(44, 67 + dy, 3, 2.4, .1, math.pi * .9, "t", .5)
    arc(50, 67 + dy, 3, 2.4, .1, math.pi * .9, "t", .5)
    for sgn in (() if small else (-1, 1)):
        line([(47 + sgn * 13, 64 + dy), (47 + sgn * 29, 61 + dy)], "d", .45)
        line([(47 + sgn * 13, 67 + dy), (47 + sgn * 28, 68 + dy)], "d", .45)
    # front paws
    for x in (41, 55):
        D.shape(ell(x, 75, 7.5, 4.2), "t")
        line([(x - 2, 76), (x - 2, 79)], "d", .45)
        line([(x + 2, 76), (x + 2, 79)], "d", .45)
    # tail: round the front, the tip flicks up
    pts = [(113, 60), (118, 68), (113, 74), (102, 76), (90, 76), (80, 75.5), (72, 74 - 2 * flick), (66, 73 - 9 * flick), (64 + 3 * flick, 72 - 17 * flick)]
    radii = [6, 6, 5.6, 5.4, 5.2, 5, 4.6, 4.2, 3.6]
    tail = np.zeros_like(body)
    for (a, ra), (b, rb) in zip(zip(pts, radii), zip(pts[1:], radii[1:])):
        x0, y0 = P(*a)
        x1, y1 = P(*b)
        tail |= D.seg(x0, y0, x1, y1, (ra + rb) / 2 * k)
    D.shape(tail, "t")
    for i in (() if small else (2, 4, 6)):
        x, y = pts[i]
        line([(x + 1.5, y - radii[i] + 2), (x - 1.5, y), (x, y + radii[i] - 2.5)], "y", .6)
    D.onto(L)
    # z letters rise from the head and grow
    for i in range(3):
        a = ((f + i * 40 / 3 + 20) % 40) / 40
        if small:
            x, y = 6 - int(a * 5), 4 - int(a * 4.5)
        else:
            x, y = 22 - int(a * 12) + int(round(math.sin(a * TAU) * 1.5)), 8 - int(a * 8)
        L.put(x, max(0, y), "z" if a < .55 else "Z", "a" if a < .75 else "d")
    # stars in the window and the room
    if not small:
        for i, (x, y) in enumerate(((55, 2), (58, 6), (63, 7), (66, 3), (56, 8))):
            tw = (f + i * 8) % 40 < 6
            L.put(x, y, "+" if tw else "·", "t" if tw else "d", opaque=False)
    return L


ALL = [
    ("coffee", "Coffee", coffee, 40, "braille", "A cup on its saucer, steam rising."),
    ("rocket-launch", "Rocket launch", rocket, 72, "line-drawing", "Countdown, lift off and the climb."),
    ("hourglass", "Hourglass", hourglass, 56, "braille", "Sand falls, then the glass turns."),
    ("waterfall", "Cliff waterfall", waterfall, 40, "line-drawing", "A curtain of water between two cliffs."),
    ("sleeping-cat", "Sleeping cat", cat, 40, "braille", "A cat asleep on a cushion."),
]
for pid, name, fn, n, tech, note in ALL:
    for size in ("large", "small"):
        live(f"{pid}-{size}", name, "neutral", size, tech, frames=n, ms=MS, note=note, bg="any", packed=True,
             fallback=f"{pid}-small" if size == "large" else None)(fn)
