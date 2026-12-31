"""The cabin among the pines at night, alive: smoke, window light, swaying tips, stars, fireflies, a bird.
One scene in three sizes. fn(W, H, f) draws frame f of FRAMES; the wind, the bird and the smoke all repeat
within the loop, so it has no seam. The full size is cropped by the start screen from row FULL.top down (the
`sky` crop in builtin_templates.rs), so the tips that the crop cuts off stay still."""
import math
from build import live
from kit import *
from scenes_forest import CABIN

FRAMES = 96
MS = 150
SKY = set(" .'`+*")

# a small cabin for the small size: same parts, 15 cells wide
CABIN_SMALL = spr(r"""
       _
   ____| |__
  /''''''''''\
 /____________\
 |▪▪▪ .---. ▪▪|
 |▪▪▪ | o | ▪▪|
 |====|___|===|
""")


class Cfg:
    """what changes from size to size: where things stand and how many there are"""
    def __init__(s, cabin, left, chimney, spill, dy, top, trees, stars, bird, flies, stars_n):
        s.cabin, s.left, s.chimney, s.spill_dx, s.dy, s.top = cabin, left, chimney, spill, dy, top
        s.trees, s.stars, s.bird, s.flies, s.stars_n = trees, stars, bird, flies, stars_n


TREES = [(.05, .93, 18), (.13, .97, 13), (.22, .9, 9), (.9, .95, 18), (.97, .98, 12), (.8, .9, 10), (.7, .84, 7)]
FULL = Cfg(CABIN, 11, 13, (-4, -5, -6), 3, 12, TREES,
           [(7, 13), (17, 12), (27, 14), (40, 13), (59, 12), (68, 13), (76, 15), (87, 12), (95, 13), (24, 16), (63, 16), (31, 12)],
           (12, 20, 30, 70, 82, 112), [(27, 22), (33, 26), (20, 25), (66, 23), (74, 27), (62, 27)], 70)
LARGE = Cfg(CABIN, 11, 13, (-4, -5, -6), 2, 0, TREES,
            [(5, 2), (12, 5), (19, 3), (28, 1), (41, 3), (46, 1), (53, 8), (66, 1), (68, 5), (9, 8), (36, 6), (22, 1)],
            (3, 14, 26, 56, 66, 80), [(17, 15), (21, 18), (12, 17), (55, 16), (61, 19), (50, 19)], 40)
SMALL = Cfg(CABIN_SMALL, 7, 7, (-3, -4), 1, 0, [(.05, .95, 9), (.14, .98, 7), (.9, .95, 9), (.97, .99, 7)],
            [(3, 1), (11, 3), (18, 1), (25, 2), (31, 4), (7, 5), (22, 5), (15, 4)],
            (3, 8, 12, 20, 24, 40), [(6, 8), (27, 9)], 14)


def ground_scene(W, H, c):
    """the still picture without the pines and fence posts, as forest_cabin draws it"""
    rng = rngs(23)
    L = Layer(W, H)
    stars(L, rng, c.stars_n, 0, int(H * .5), roles="dtd", chars="....'`+*")
    L.over(disc_layer(W, H, int(W * .8), int(H * .2) * 2, max(3, int(H * .13)), lambda F, d: np.clip(.9 - .45 * (d / max(3, H * .13)) ** 2, 0, 1), role="t", ramp=" .:-=+*#"))
    far = [(-5, H * .52), (W * .12, H * .4), (W * .3, H * .5), (W * .5, H * .42), (W * .72, H * .52), (W * .9, H * .44), (W + 5, H * .5)]
    f = crest(far)
    for x in range(W):
        yc = int(float(f(x + .5)))
        for y in range(yc, int(H * .75)):
            L.put(x, y, " ", "f", opaque=True)
        L.put(x, yc, "^" if x % 2 == 0 else "'", "f")
        for k in range(1, 4):
            if (x + k * 2) % 3 == 0:
                L.put(x, yc + k, "^" if k % 2 else ":", "f")
    ground = int(H * .78)
    hill = [(-5, ground - 1), (W * .3, ground - 3), (W * .6, ground - 2), (W * .8, ground - 3), (W + 5, ground)]
    mountains(L, hill, H, edge="d", fill="d", fade=H * .2, gap=3, lit_dots=True)
    cx = int(W * .46)
    top = ground - len(c.cabin) + 2 + c.dy
    L.sprite(cx - c.left, top, c.cabin, "t")
    for dx in c.spill_dx:
        L.text(cx + dx, ground + 1 + c.dy, "·", "y", transparent=" ")
    for y in range(ground + 1 + c.dy, H):
        k = y - ground - c.dy
        w = 3 + k * 2
        L.text(cx + 2 - w // 2, y, "(" + "_" * max(1, w - 2) + ")" if k % 2 else "'" + "." * max(1, w - 2) + "'", "d")
    return L, cx, ground, top


class Scene:
    """one size: the still picture, then what moves on it"""
    def __init__(s, W, H, c):
        s.W, s.H, s.c = W, H, c
        L, s.cx, s.ground, s.cab_top = ground_scene(W, H, c)
        lines, roles = L.lines()
        s.base = [[[ch, r] for ch, r in zip(a, b)] for a, b in zip(lines, roles)]
        x0 = s.cx - c.left
        rows = range(s.cab_top, s.cab_top + len(c.cabin))
        cols = range(x0, x0 + max(map(len, c.cabin)) + 1)
        s.x0 = x0
        s.chim = (x0 + c.chimney, s.cab_top)               # the two cells of `__` on the chimney
        find = lambda ch: [(x, y) for y in rows for x in cols if 0 <= y < H and s.base[y][x][0] == ch]
        s.panes, s.knob = find("▪"), find("o")
        s.spill = [(s.cx + dx, s.ground + 1 + c.dy) for dx in c.spill_dx]

    def frame(s, f):
        W, H, c = s.W, s.H, s.c
        g = [[list(cell) for cell in row] for row in s.base]

        def put(x, y, ch, role, over=None):
            if 0 <= x < W and 0 <= y < H and (over is None or g[y][x][0] in over):
                g[y][x] = [ch, role if ch != " " else "."]

        # pines; a breath of wind crosses from left to right twice a loop and bends the tips
        for x, b, h in c.trees:
            hh = max(5, int(h * H / 30))
            P = Layer(W, H)
            px, base = int(x * W), int(b * H) - 1
            pine(P, px, base, hh, "g", fill=":;", trunk=1)
            t = (f - int(x * 20)) % 48
            lean = 2 if 4 <= t < 12 else 1 if t < 4 or 12 <= t < 16 else 0
            top = base - hh + 1
            if top < c.top:                        # its tip is cut off by the crop, so it stays still
                lean = 0
            rows = []
            for y in range(H):
                row = [[ch, r] if cov else None for ch, r, cov in zip(P.ch[y], P.role[y], P.cover[y])]
                shift = 1 if (lean >= 1 and y == top) or (lean == 2 and y in (top + 1, top + 2)) else 0
                if shift:
                    row = [None] + row[:-1]
                rows.append(row)
            for y in range(H):
                for i, cell in enumerate(rows[y]):
                    if cell:
                        g[y][i] = [str(cell[0]), str(cell[1]) if cell[0] != " " else "."]
        for x in range(int(W * .26), int(W * .6), 5):
            put(x, s.ground + 1 + c.dy, "|", "d")

        # window light: each pane dips on its own, the step light breathes with them
        for i, (x, y) in enumerate(s.panes):
            t = (f + i * 7) % 32
            put(x, y, "▪", "t" if t in (9, 10) and i % 3 == 0 else "d" if t in (20, 22) and i % 2 == 0 else "y")
        for y in range(s.cab_top, s.cab_top + len(c.cabin)):
            for x in range(s.x0, s.cx + 2):
                if g[y][x][0] in "-'." and any(abs(x - px) <= 2 and abs(y - py) == 1 for px, py in s.panes) and s.base[y][x][0] != " ":
                    if "|" in (s.base[y][x - 1][0], s.base[y][x + 1][0]) or s.base[y][x][0] == "-":
                        g[y][x][1] = "y"
        for x, y in s.knob:
            put(x, y, "o", "y")
        for i, (x, y) in enumerate(s.spill):
            t = (f + i * 5) % 24
            put(x, y, "·", "d" if t in (3, 4, 14) else "y")

        # stars that twinkle, in the open sky only
        for i, (x, y) in enumerate(c.stars):
            t = (f + i * 11) % (32 if i % 2 else 48)
            ch, role = (("*", "t") if t < 2 else ("+", "t") if t < 5 else ("+", "d") if t < 8 else
                        ("·", "d") if t < 24 else (".", "f"))
            put(x, y, ch, role, SKY)

        # one bird glides over once a loop, flapping now and then
        row, a, b, c2, d2, run = c.bird
        bx = -2 + round((f + 26) % FRAMES * run / FRAMES)     # off both edges at the ends of its run
        by = row + (1 if a <= bx < b or c2 <= bx < d2 else 0)
        wing = ("\\v/", "-v-", "/^\\", "-v-")[((f // 2) % 4) if (f % 32) < 16 else 1]
        for i, ch in enumerate(wing):
            x = bx - 1 + i
            if not (s.chim[0] - 3 <= x <= s.chim[0] + 4):
                put(x, by, ch, "d", set(" .'`+*^:·"))

        # smoke: a puff every 12 frames, rising off the chimney and leaning away on the wind
        faint = set(" .'`+*^:·~-()_\\v/|")
        for born in range(0, FRAMES, 12):
            age = (f - born) % FRAMES
            if age >= 40:
                continue
            rise = 1 if age < 7 else 2
            x = s.chim[0] + (0 if age < 7 else int((age - 6) * .55))
            y = s.chim[1] - rise
            shape, role = (("()", "t") if age < 4 else ("(_)", "t") if age < 10 else ("(  )", "t") if age < 15 else
                           ("( ~)", "d") if age < 22 else ("~ ~", "d") if age < 29 else ("~ ·", "d") if age < 34 else ("·  ·", "f"))
            for i in range(-1, len(shape) + 1):          # clear air around the puff
                put(x + i, y, " ", ".", faint)
            for i, ch in enumerate(shape):
                if ch != " ":
                    put(x + i, y, ch, role, faint)

        # fireflies wandering low between the trees
        for i, (x0, y0) in enumerate(c.flies):
            period = 48 if i % 2 else 96
            ang = math.tau * ((f + i * 17) % period) / period
            x = round(x0 + 3 * math.sin(ang + i))
            y = round(y0 + 1.2 * math.sin(2 * ang + i * 2))
            glow = math.sin(math.tau * ((f + i * 9) % 32) / 32)
            if glow > -.1:
                put(x, y, "•" if glow > .8 else "·", "y" if glow > .25 else "d", set(" .'`·"))

        out = Layer(W, H)
        out.ch = np.array([[ch for ch, _ in row] for row in g], dtype="<U1")
        out.role = np.array([[r for _, r in row] for row in g], dtype="<U1")
        return out


_SCENES = {}


def scene(W, H, c):
    if (W, H) not in _SCENES:
        _SCENES[(W, H)] = Scene(W, H, c)
    return _SCENES[(W, H)]


NAME = "Cabin at night"
NOTE = "A cabin among the pines at night: smoke from the chimney, lit windows, fireflies and a bird."
for pid, size, c, fall in [("forest-cabin-night", "full", FULL, "forest-cabin-night-large"),
                           ("forest-cabin-night-large", "large", LARGE, "forest-cabin-night-small"),
                           ("forest-cabin-night-small", "small", SMALL, None)]:
    live(pid, NAME, "forest", size, "ascii-shading", frames=FRAMES, ms=MS, packed=True, note=NOTE,
         techniques=["ascii-shading", "line-drawing"], fallback=fall)(
        lambda W, H, f, c=c: scene(W, H, c).frame(f))
