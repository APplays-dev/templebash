"""masters: the large drawing of a picture, from which the app makes other sizes and crops.
Each keeps the composition of its picture and adds detail that only fits at this size."""
import math
import numpy as np
from kit import *
from build import REG, piece
from scenes_neutral import bez

W, H = 160, 46


def master(of):
    """register fn as the master of the piece `of`: same name, theme and technique"""
    def deco(fn):
        p = next(p for p in REG if p["id"] == of)
        stem = of[: -len("-full")] if of.endswith("-full") else of
        piece(stem + "-master", p["name"], p["theme"], "full", p["technique"], p["techniques"],
              fallback=of, bg=p["bg"], dims=(W, H))(fn)
        return fn
    return deco


# ---------- shared ----------
def dust(L, rng, fn, y0, y1, n, roles="ff", chars="..'`."):
    """a drift of fine marks along the curve y = fn(x)"""
    for _ in range(n):
        x = int(rng.integers(0, L.W))
        y = int(round(fn(x) + rng.normal(0, 1.7)))
        if y0 <= y < y1 and not L.cover[y, x]:
            L.put(x, y, chars[int(rng.integers(0, len(chars)))], roles[int(rng.integers(0, len(roles)))], opaque=False)


def solid(L, x, y, rows, role="t"):
    """a sprite that hides what stands behind it, from the first to the last mark of each row"""
    for j, row in enumerate(rows):
        for i in range(len(row) - len(row.lstrip()), len(row.rstrip())):
            L.put(x + i, y + j, row[i], role)


def reflect(L, shore, rng, roles=("d", "f"), keep=.6, ripple="~-"):
    """water below row `shore` that mirrors what stands above it, more broken with depth"""
    turn = {"/": "\\", "\\": "/", "^": "v", "v": "^", "┌": "└", "┐": "┘", "└": "┌", "┘": "┐", "_": "¯", "'": ",", ",": "'"}
    for y in range(shore + 1, L.H):
        k = (y - shore) / max(1, L.H - shore)
        src = shore - (y - shore) * 2
        sway = int(round(math.sin(y * 1.9) * (1 + 2 * k)))
        for x in range(L.W):
            c = L.ch[src, x - sway] if 0 <= x - sway < L.W and src >= 0 else " "
            if c != " " and c not in ".'`" and rng.random() < keep - .35 * k:
                L.put(x, y, turn.get(c, c), roles[0] if k < .4 else roles[1])
            elif rng.random() < .07 + .05 * k:
                L.put(x, y, ripple[int(rng.integers(0, len(ripple)))], roles[1], opaque=False)


def scatter(L, rng, x0, x1, y0, y1, n, chars, role):
    """marks on the empty cells of a patch"""
    for _ in range(n):
        x, y = int(rng.integers(x0, x1)), int(rng.integers(y0, y1))
        if 0 <= x < L.W and 0 <= y < L.H and not L.cover[y, x]:
            L.put(x, y, chars[int(rng.integers(0, len(chars)))], role, opaque=False)


def moon_face(cx, cy, r, craters, ramp=" .:-=+*#%", role="t"):
    """a moon or planet lit from the upper left, with craters and a faint halo; cy in units"""
    F = Field(W, H)
    d = np.sqrt((F.U - cx) ** 2 + (F.V - cy) ** 2)
    F.paint((d > r) & (d < r * 1.7), ink=np.clip(1 - (d - r) / (r * .7), 0, 1) * .2, role="f", occ=False)
    nx, ny = (F.U - cx) / r, (F.V - cy) / r
    nz = np.sqrt(np.clip(1 - nx ** 2 - ny ** 2, 0, 1))
    lit = np.clip(.12 + 1.0 * (nx * -.32 + ny * -.3 + nz * .84), 0, 1)
    lit = lit * (.78 + .32 * fbm(F.U * .22, F.V * .22, 8, 4))
    for mx, my, mr in craters:
        dd = np.sqrt((nx - mx) ** 2 + (ny - my) ** 2)
        lit = lit * (1 - .42 * smooth(mr, mr * .6, dd))
        lit = np.where((dd > mr * .9) & (dd < mr * 1.15) & (nx + ny > mx + my), np.clip(lit + .22, 0, 1), lit)
    F.paint(d <= r, ink=np.clip(lit, 0, 1), role=role)
    return F.ascii(ramp=ramp, gain=1.1)


CRATERS = [(-.36, -.28, .24), (.22, .12, .34), (-.14, .46, .19), (.46, -.38, .15), (-.55, .16, .12), (.08, -.56, .1),
           (.55, .42, .14), (.02, -.14, .08), (-.3, .18, .09)]


# ---------- temple ----------
def column(L, x, top, floor):
    """a fluted column seven cells wide: volute capital, shaft, two-row base"""
    L.text(x, top, "╔═════╗", "t")
    L.text(x, top + 1, "@╲▁▁▁╱@", "t")
    for y in range(top + 2, floor - 1):
        k = (y - top - 2) / max(1, floor - top - 3)
        L.text(x + 1, y, "│┊║┊▒" if k < .9 else "│┊║▒▒", "t")
        L.put(x + 2, y, "┊", "d"); L.put(x + 4, y, "┊", "d"); L.put(x + 5, y, "│", "t")
    L.text(x, floor - 1, "╒╧╧╧╧╧╕", "t")
    L.text(x, floor, "╘═════╛", "d")


def figure(L, x, base, kind, role="d"):
    """a small carved figure for the pediment and the roof"""
    rows = [[" o ", "/|\\", "/ \\"], [" o/", "/| ", "/ \\"], ["\\o ", " |\\", "/ \\"], [" o ", "<|>", "/_\\"]][kind % 4]
    L.sprite(x - 1, base - 2, rows, role)


@master("temple-full")
def temple_master(W, H):
    rng = rngs(150)
    L = Layer(W, H)
    cx = W // 2
    stars(L, rng, 120, 0, 16, roles="ddft", chars="......'`+*")
    for x, y in [(14, 4), (141, 3), (26, 11), (128, 12)]:
        sparkle(L, x, y)
    L.over(sun_disc(W, H, cx, 15, 14, "t", ramp=" .:-=+*"))
    rays(L, cx, 15, 17, 30, 36, "d", math.pi * .9, math.pi * 2.1)
    rays(L, cx, 15, 32, 40, 30, "f", math.pi * .95, math.pi * 2.05)
    hz = 31
    far = [(-5, 27), (10, 19), (19, 24), (27, 16), (44, 29), (58, 25), (101, 25), (118, 27), (133, 17), (141, 23), (150, 18), (W + 5, 28)]
    mountains(L, far, hz + 4, edge="f", fill="f", fade=8, gap=4, snow=22)
    mid = [(-5, 30), (8, 27), (22, 31), (38, 25), (52, 33), (108, 33), (121, 26), (137, 31), (151, 27), (W + 5, 30)]
    mountains(L, mid, hz + 6, edge="d", fill="d", fade=6, gap=3, lit_dots=True)

    cols, colw, gapw = 8, 7, 4
    tw = cols * colw + (cols - 1) * gapw + 4
    x0 = cx - tw // 2
    x1 = x0 + tw - 1
    floor, top = 35, 19
    ex0, ex1 = x0 - 1, x1 + 1
    # the shaded wall behind the columns, with blocks of stone and a lit doorway
    for y in range(top, floor + 1):
        for x in range(x0 + 1, x1):
            L.put(x, y, " ", opaque=True)
            if y % 3 == 0:
                L.put(x, y, "_" if (x + y) % 9 else "|", "f")
            elif (x + (y // 3) * 5) % 11 == 0:
                L.put(x, y, "|", "f")
    for y in range(23, floor + 1):
        for x in range(cx - 2, cx + 3):
            L.put(x, y, " ", opaque=True)
    L.text(cx - 3, 22, "╭─────╮", "d")
    for y in range(23, floor + 1):
        L.put(cx - 3, y, "│", "d"); L.put(cx + 3, y, "│", "d")
    for y, s in [(28, " ( "), (29, " )\\"), (30, "(  )"), (31, " )( "), (32, "\\__/"), (33, " || "), (34, "_||_")]:
        L.text(cx - 2 if len(s) > 3 else cx - 1, y, s, "y" if y < 32 else "d")
    for c in range(cols):
        column(L, x0 + 2 + c * (colw + gapw), top, floor)
    # architrave, frieze with triglyphs and carved panels, cornice with teeth
    for y in range(13, top):
        for x in range(ex0, ex1 + 1):
            L.put(x, y, " ", opaque=True)
    L.hline(ex0, ex1, 18, "═", "t")
    for x in range(ex0 + 1, ex1, 2):
        L.put(x, 17, "·", "d")
    L.hline(ex0, ex1, 16, "─", "t")
    for i in range(cols * 2 - 1):
        x = x0 + 3 + i * (colw + gapw) // 2
        L.text(x, 14, "╷╷╷", "t"); L.text(x, 15, "╵╵╵", "t")
        if x + 5 < x1:
            L.text(x + 3, 14, [" o ", "\\o/", " o>", "<o "][i % 4], "d")
            L.text(x + 3, 15, ["/\\", " |", "/|", "|\\"][i % 4], "d")
    L.hline(ex0 - 1, ex1 + 1, 13, "━", "t")
    for x in range(ex0, ex1 + 1, 3):
        L.put(x, 12, "╥", "d")
    for y in range(13, 19):
        L.put(ex0, y, "┃", "t"); L.put(ex1, y, "┃", "t")
    # pediment with its sculpture, and the statues on the roof
    base, peak = 11, 3
    xa, xb = ex0 - 2, ex1 + 2
    pf = lambda x: base + 1 - (base - peak) * (1 - abs(x - cx) / ((xb - xa) / 2.0))
    for x in range(xa, xb + 1):
        for y in range(int(math.ceil(float(pf(x + .5)))), base + 2):
            L.put(x, y, " ", "f", opaque=True)
    ridge(L, pf, xa, cx, "t")
    ridge(L, pf, cx, xb, "t")
    ridge(L, lambda x: pf(x) + 1.6, xa + 14, cx, "d")
    ridge(L, lambda x: pf(x) + 1.6, cx, xb - 14, "d")
    L.hline(xa + 1, xb - 1, 12, "─", "t")
    L.put(xa, 12, "└", "t"); L.put(xb, 12, "┘", "t")
    L.sprite(cx - 4, 6, [" .-\"\"\"-.", "/  .-.  \\", "| ( @ ) |", "\\  '-'  /", " '-...-'"], "t")
    for k, dx in enumerate([9, 15, 21]):
        figure(L, cx - dx, 11, k + 1); figure(L, cx + dx, 11, k + 2)
    for dx in (27, 33):
        L.text(cx - dx - 2, 11, "_o__/", "d"); L.text(cx + dx - 2, 11, "\\__o_", "d")
    L.sprite(cx - 2, 0, [" \\|/", "--O--", " /_\\"], "a")
    for x in (ex0, ex1):
        L.sprite(x - 1, 9, ["\\|/", " Y", "/_\\"], "t")
    # steps of single stones
    for k in range(4):
        y = floor + 1 + k
        w0, w1 = x0 - 3 - k * 3, x1 + 3 + k * 3
        for x in range(w0, w1 + 1):
            L.put(x, y, "|" if (x + k * 5) % 13 == 0 else "_", "t" if k % 2 == 0 else "d", opaque=True)
        L.put(w0 - 1, y, "|", "t"); L.put(w1 + 1, y, "|", "t")
    # braziers, cypresses and olive trees on both sides
    for bx in (x0 - 17, x1 + 17):
        L.sprite(bx - 2, 30, ["  (", " ) )\\", "( ( )"], "y")
        L.put(bx, 31, "^", "r")
        L.sprite(bx - 2, 33, ["\\===/", " \\ /", "  |", "  |", "  |", " /|\\", "/___\\"], "t")
    for x, h, role in [(4, 17, "d"), (10, 23, "d"), (17, 14, "f"), (142, 15, "f"), (149, 22, "d"), (155, 18, "d")]:
        for k in range(h):
            y = 39 - h + k
            hw = 0 if k < 2 else 1 if k < h * .35 else 2 if k < h - 2 else 1
            for j in range(-hw, hw + 1):
                L.put(x + j, y, "(" if j == -hw and hw else ")" if j == hw and hw else ":;"[(j + k) % 2] if hw else "^", role)
        L.put(x, 39, "|", "d"); L.put(x, 40, "|", "d")
    for x, seed in [(24, 3), (135, 9)]:
        tree_round(L, x, 38, 8, 6, "d", seed=seed, trunk_role="t")
    # paved court and the pool that mirrors the front
    for y in range(40, H):
        k = y - 39
        for i in range(-9, 10):
            x = cx + i * (9 + k * 2)
            L.put(x, y, "/" if i < 0 else "\\" if i > 0 else " ", "f", opaque=False)
    for x in range(W):
        L.put(x, 40, "_", "d", opaque=False)
    for x in range(cx - 26, cx + 27):
        L.put(x, 41, "═", "t", opaque=True)
    for y in range(42, H):
        w = 26 + (y - 41) * 3
        L.put(cx - w, y, "/", "t"); L.put(cx + w, y, "\\", "t")
        for x in range(cx - w + 1, cx + w):
            L.put(x, y, " ", opaque=True)
            over = (x - x0 - 2) % (colw + gapw)
            if x0 < x < x1 and over in (1, 5) and (y + x) % 3:
                L.put(x, y, "¦" if y < 44 else ":", "d")
            elif rng.random() < .1:
                L.put(x, y, "~-"[int(rng.integers(0, 2))], "f")
        L.text(cx - 3 + (y % 2), y, "=-=" if y % 2 else "-=-", "y")
    for x, y in [(30, 43), (120, 44), (112, 42), (44, 45)]:
        L.text(x, y, "(__@_)", "g")
    for x, y, i in [(22, 6, 0), (31, 8, 1), (120, 5, 1), (134, 9, 3), (44, 3, 0), (104, 2, 1)]:
        L.text(x, y, GULL[i], "d")
    grass(L, rng, 0, 30, lambda x: 44 + (x % 2), "d", p=.4)
    grass(L, rng, 130, W, lambda x: 44 + (x % 2), "d", p=.4)
    return L


# ---------- moon over mountains ----------
@master("midnight-moon-mountains")
def moon_master(W, H):
    rng = rngs(151)
    L = Layer(W, H)
    dust(L, rng, lambda x: 20 - x * .13, 0, 24, 340)
    stars(L, rng, 150, 0, 28)
    for x, y, c in [(18, 4, 1), (47, 9, 0), (12, 14, 1), (139, 6, 0), (70, 4, 1), (150, 17, 0), (33, 17, 0)]:
        sparkle(L, x, y) if c else L.put(x, y, "*", "t")
    L.text(52, 3, "-------=*", "t"); L.text(52, 3, "----", "f")
    L.over(moon_face(106, 24, 17, CRATERS))
    for x, y, a in [(66, 11, CLOUD_L), (122, 15, CLOUD_M), (24, 7, CLOUD_S)]:
        L.sprite(x, y, a, "f")
    for y, x0, n in [(13, 84, 24), (15, 92, 34), (10, 112, 18)]:
        for x in range(x0, x0 + n):
            L.put(x, y, "~" if x % 7 < 2 else "-", "d")
    shore = 35
    ridges = [
        (jag(rng, W, 15, 27, (14, 24)), "f", "f", 8, 4, 19),
        (jag(rng, W, 20, 30, (12, 21)), "d", "f", 9, 3, 23),
        (jag(rng, W, 25, 33, (10, 18)), "d", "d", 8, 3, 0),
        (jag(rng, W, 29, 35, (9, 15)), "t", "d", 6, 2, 0),
    ]
    for pts, edge, fill, fade, gap, snow in ridges:
        mountains(L, pts, shore, edge=edge, fill=fill, fade=fade, gap=gap, snow=snow, lit_dots=edge == "t")
    # the forest along the water
    x = 1
    while x < W - 1:
        h = int(rng.integers(3, 7))
        if not (92 < x < 118):
            pine(L, x, shore - 1, h, "d" if h < 5 else "t", fill=":", trunk=1, hwmax=2)
        x += int(rng.integers(3, 8))
    # a cabin with a lit window in the clearing
    solid(L, 97, shore - 6, spr(r"""
     __ (
   _|  |_)___
  /__________\
  |  _   __  |
  | |#| |::| |
  |_|_|_|__|_|
"""))
    L.text(101, shore - 2, "#", "y"); L.text(105, shore - 2, "::", "y")
    L.hline(0, W - 1, shore + 1, "¯", "d")
    reflect(L, shore + 1, rng)
    for y in range(shore + 2, H):
        k = y - shore - 2
        for x in range(104 - 3 - k, 104 + 6 + k):
            if rng.random() < .55 - .03 * k:
                L.put(x, y, "=" if k < 4 else "-", "t")
    L.sprite(58, 40, ["     |\\", "     |_\\", "  ___|_____", "  \\  o o  /", "~~~\\_____/~~~"], "t")
    for x, b, h in [(5, 45, 17), (13, 46, 12), (20, 45, 8), (150, 45, 18), (142, 46, 11), (156, 46, 13)]:
        pine(L, x, b - 1, h, "t", fill=":;", trunk=1)
    for x, y, w in [(28, 45, 7), (37, 45, 5), (126, 44, 8), (135, 45, 4)]:
        rock(L, x, y, w, "d")
    for x in list(range(24, 36)) + list(range(112, 126)):
        if rng.random() < .6:
            L.put(x, 44, "|", "d"); L.put(x, 43, "!,'"[int(rng.integers(0, 3))], "d")
    return L


# ---------- night city ----------
def tower(L, rng, x, w, top, base, role, roof, pl, lit="y"):
    """a block with windows and one of several roofs"""
    building(L, x, w, top, base, role, rng, "flat", pl=pl, wl=pl / 2, lit=lit)
    mx = x + w // 2
    if roof == "spire" and top > 6:
        L.put(mx, top, "┴", role)
        for k in range(1, 5):
            L.put(mx, top - k, "│" if k < 4 else "╷", role)
        L.put(mx, top - 5, "·", "r")
    elif roof == "tank":
        L.text(mx - 2, top - 3, "╭───╮", role); L.text(mx - 2, top - 2, "│≡≡≡│", role); L.text(mx - 2, top - 1, "╰┬─┬╯", role)
    elif roof == "dome":
        L.text(mx - 3, top - 1, "╭─┴─┴─╮", role); L.text(mx - 1, top - 2, "╭┴╮", role); L.put(mx, top - 3, "╿", role)
    elif roof == "step":
        L.text(x + 2, top - 1, "┌" + "─" * max(0, w - 6) + "┐", role)
        L.text(x + 3, top - 2, "┌" + "─" * max(0, w - 8) + "┐", role)
    elif roof == "antenna":
        for k in range(1, 4):
            L.put(x + 2, top - k, "┼", role)
        L.put(x + 2, top - 4, "°", "r")


def skyline(L, rng, base, tops, widths, role, pl, roofs, gap=(0, 2), lit="y"):
    x, k = int(rng.integers(0, 3)) - 2, 0
    while x < L.W:
        w = int(rng.integers(*widths)) | 1
        tower(L, rng, x, w, int(rng.integers(*tops)), base, role, roofs[k % len(roofs)], pl, lit)
        x += w + int(rng.integers(*gap))
        k += 1


CLOCK = spr(r"""
       |
       A
      /_\
     |   |
   __|___|__
  |  .---.  |
  | /  |  \ |
  | |  o--| |
  | \     / |
  |  '---'  |
  |_________|
""")


@master("midnight-night-city")
def night_master(W, H):
    rng = rngs(152)
    L = Layer(W, H)
    stars(L, rng, 150, 0, 22)
    for x, y in [(12, 4), (66, 6), (150, 12), (40, 10)]:
        sparkle(L, x, y)
    L.over(moon_face(126, 22, 14, CRATERS, ramp=" .:-=+*#"))
    for x, y, a in [(100, 6, CLOUD_M), (134, 14, CLOUD_S), (20, 6, CLOUD_L), (78, 3, CLOUD_S)]:
        L.sprite(x, y, a, "f")
    L.text(44, 4, "-+-o)=>", "t"); L.text(36, 4, "· · · · ", "f")
    base = 35
    skyline(L, rng, base, (13, 24), (6, 12), "f", .06, ["flat", "antenna", "flat", "step"], (0, 1))
    skyline(L, rng, base, (19, 28), (7, 13), "d", .16, ["flat", "dome", "tank", "spire", "step"], (1, 4))
    skyline(L, rng, base, (26, 32), (9, 17), "t", .34, ["flat", "tank", "flat", "antenna", "step"], (2, 7))
    L.sprite(48, base - len(CLOCK) + 1, CLOCK, "t", opaque_space=True)
    L.text(52, base - 6, "o", "y")
    for y in range(base - 1, base + 1):
        L.text(50, y, "│ ▪ ▪ ▪ │" if y % 2 else "│       │", "d")
    # embankment with lamps, then the river
    L.hline(0, W - 1, base + 1, "▔", "t")
    for x in range(6, W, 12):
        L.put(x, base, "┬", "t"); L.put(x, base - 1, "│", "t"); L.put(x, base - 2, "o", "y")
    for y in range(base + 2, H):
        d = y - base - 2
        for x in range(W):
            src = L.ch[max(0, base - 2 - 3 * d), x]
            v = rng.random()
            if src == "▪" and v < .8:
                L.put(x, y, "¦" if d < 4 else ":", "y")
            elif src in "│┌┐└┘" and v < .5 - .04 * d:
                L.put(x, y, "¦" if d < 3 else ":", "f")
            elif v < .1:
                L.put(x, y, "~" if v < .05 else "-", "f", opaque=False)
        for x in range(123 - d, 130 + d):
            if rng.random() < .5:
                L.put(x, y, "=" if d < 4 else "-", "t")
    # a suspension bridge in front of the far bank
    deck = 41
    towers = [58, 112]
    for x in range(20, W):
        L.put(x, deck, "═", "t", opaque=True)
        L.put(x, deck + 1, "╤" if x % 6 == 0 else "─", "d", opaque=True)
    for t in towers:
        for y in range(deck - 12, deck + 4):
            L.text(t, y, "║║", "t")
        for y in (deck - 12, deck - 8, deck - 4):
            L.text(t, y, "╠╣", "t")
        L.text(t, deck - 13, "╦╦", "t")
    a, b = towers
    cable = lambda x: deck - 2 - 10 * ((x + .5 - (a + b + 2) / 2) / ((b - a) / 2)) ** 2
    ridge(L, cable, a + 2, b, "t")
    ridge(L, lambda x: deck - 2 - (a - x) * 10 / 34, a - 34, a, "t")
    ridge(L, lambda x: deck - 2 - (x - b - 2) * 10 / 34, b + 2, b + 36, "t")
    for x in range(a + 5, b - 2, 4):
        for y in range(int(cable(x)) + 1, deck):
            L.put(x, y, "¦", "f", opaque=False)
    for x, art in [(30, "o=o"), (75, "o==o"), (96, "o=o"), (134, "o==o")]:
        L.text(x, deck - 1, art, "a")
    L.sprite(14, 41, ["      _|_", "  ___|▪▪▪|__", "  \\ o o o o /", "~~~\\_______/~~~"], "t")
    L.sprite(128, 43, ["    |\\", "  __|_\\__", "~~\\_____/~~"], "d")
    return L


# ---------- city by day ----------
def shop(L, x, w, y, sign):
    """a ground floor with a sign, a striped awning, a window and a door"""
    for yy in range(y, y + 4):
        L.text(x + 1, yy, " " * (w - 2), "t") if False else None
        for xx in range(x + 1, x + w - 1):
            L.put(xx, yy, " ", opaque=True)
    L.text(x + (w - len(sign)) // 2, y, sign, "t")
    for xx in range(x + 1, x + w - 1):
        L.put(xx, y + 1, "▼" if xx % 2 else "▽", "r" if xx % 2 else "y")
    L.text(x + 1, y + 2, "[" + "_" * (w - 8) + "]", "b")
    L.text(x + w - 5, y + 2, "┌─┐", "t"); L.text(x + w - 5, y + 3, "│·│", "t")


CAR = ["  __/¯¯|__", " |_(o)__(o)|"]
BUS = [" ________________", "|[] [] [] [] [] |", "'-(o)--------(o)'"]


@master("daylight-city-skyline")
def day_master(W, H):
    rng = rngs(153)
    L = Layer(W, H)
    sky_gradient(L, 0, 30, "f", ".", p0=16, p1=6)
    L.over(sun_disc(W, H, 22, 15, 10, "y", ramp=" .:-=+*#"))
    rays(L, 22, 15, 12, 19, 18, "y", 0, 2 * math.pi)
    for x, y, a, role in [(44, 3, CLOUD_L, "d"), (92, 7, CLOUD_M, "d"), (128, 2, CLOUD_L, "d"), (66, 10, CLOUD_S, "f"), (112, 13, CLOUD_S, "f"), (6, 14, CLOUD_S, "f")]:
        L.sprite(x, y, a, role)
    L.sprite(73, 1, spr(r"""
   _.--._
 .'/ || \'.
 | | || | |
 '.\ || /.'
   '\||/'
    |  |
    [##]
"""), "r")
    L.text(100, 3, "--==>>-", "d"); L.text(86, 3, "- - - - - - ", "f")
    base = 36
    skyline(L, rng, base, (15, 25), (6, 12), "f", .05, ["flat", "antenna", "step", "flat"], (0, 1), lit="b")
    skyline(L, rng, base, (20, 29), (7, 13), "d", .2, ["spire", "flat", "dome", "tank", "step"], (1, 4), lit="b")
    x, k = 1, 0
    signs = ["BOOKS", "BAKERY", "CAFE", "PLANTS", "TOYS", "MAPS", "TEA", "BIKES"]
    gaps = []
    while x < W - 10:
        w = int(rng.integers(13, 19)) | 1
        top = int(rng.integers(23, 29))
        tower(L, rng, x, w, top, base, "t", ["flat", "tank", "step", "antenna"][k % 4], .0)
        for yy in range(top + 2, base - 4, 2):
            for xx in range(x + 2, x + w - 3, 3 + k % 2):
                L.text(xx, yy, ["[]", "▤▤", "::", "||"][k % 4], "b" if (xx + yy + k) % 5 else "d")
        shop(L, x, w, base - 3, signs[k % len(signs)])
        x += w + int(rng.integers(3, 6))
        gaps.append(x - 2)
        k += 1
    # pavement, trees, lamps and people, then the road
    L.hline(0, W - 1, base + 1, "▔", "t")
    for x in range(8, W - 4, 19):
        L.sprite(x - 2, base - 1, [" (@@)", "(@@@@)"], "g")
        L.put(x, base + 1, "|", "d")
    for x in gaps[::2]:
        for y in range(base - 4, base + 1):
            L.put(x, y, "│", "t")
        L.text(x - 1, base - 5, "╭o╮", "y")
    for x, k in [(12, 0), (33, 1), (52, 2), (69, 0), (101, 2), (118, 1), (147, 0)]:
        figure(L, x, base + 3, k, "t")
    L.hline(0, W - 1, base + 4, "─", "d")
    L.sprite(24, base + 5, CAR, "r"); L.sprite(63, base + 5, BUS, "b"); L.sprite(108, base + 5, CAR, "g"); L.sprite(139, base + 5, CAR, "t")
    for x in range(0, W, 8):
        L.text(x, H - 1, "----", "y")
    for x, y, i in [(56, 12, 0), (60, 14, 1), (108, 9, 0), (50, 17, 3), (146, 12, 1), (151, 10, 0)]:
        L.text(x, y, GULL[i], "t")
    return L


# ---------- sunrise over the coast ----------
TALL_LIGHT = spr(r"""
      _|_
     /___\
  __|_o_o_|__
   \ |||||| /
    |▒▒▒▒▒▒|
    |  []  |
    |▒▒▒▒▒▒|
    /      \
    |  []  |
   /▒▒▒▒▒▒▒▒\
   |        |
   |  .--.  |
  /___|__|___\
""")
BOAT = ["    |\\", "    | \\", "   /|  \\", "  /_|___\\", " \\=======/"]


@master("daylight-sunrise-coast")
def coast_master(W, H):
    rng = rngs(154)
    L = Layer(W, H)
    hz, cx = 23, 98
    for x, y, a, role in [(8, 2, CLOUD_L, "d"), (40, 7, CLOUD_M, "d"), (122, 1, CLOUD_L, "d"), (139, 8, CLOUD_M, "f"), (70, 3, CLOUD_S, "f"), (58, 13, CLOUD_S, "f"), (146, 16, CLOUD_S, "f")]:
        L.sprite(x, y, a, role)
    sky_gradient(L, 0, hz, "y", ".", p0=18, p1=4)
    for y, x0, n in [(17, 116, 30), (19, 104, 44), (14, 40, 22), (18, 56, 26)]:
        for x in range(x0, x0 + n):
            L.put(x, y, "=" if x % 9 < 3 else "-", "f")
    rays(L, cx, hz * 2, 17, 26, 19, "y", clip_row=hz)
    rays(L, cx, hz * 2, 28, 34, 25, "f", clip_row=hz)
    L.over(sun_disc(W, H, cx, hz * 2, 15, "y", clip_row=hz))
    # islands on the horizon
    for x0, x1, top, role in [(52, 74, 19, "d"), (118, 150, 18, "d"), (134, W, 20, "t")]:
        for x in range(x0, x1):
            h = int(round((hz - top) * math.sin(math.pi * (x - x0) / (x1 - x0)) ** .7 + .7 * math.sin(x * .9)))
            for y in range(hz - max(0, h), hz):
                L.put(x, y, "^" if y == hz - h else "'" if (x + y) % 3 == 0 else " ", role, opaque=True)
    for x in range(W):
        L.put(x, hz, "_" if x % 2 else "-", "f", opaque=False)
    sea(L, hz + 1, H - 7, rng, "b", glint_x=cx, spread=20)
    for x, y in [(66, 24), (120, 28), (146, 24)]:
        L.sprite(x, y, ["  |\\", " _|_\\_", " \\___/"], "t")
    L.sprite(84, 30, BOAT, "t")
    L.sprite(132, 33, BOAT, "d")
    # the headland with its lighthouse and two houses
    head = [(-5, 20), (7, 14), (25, 15), (33, 21), (43, 25), (52, 31), (60, 36), (66, H + 9)]
    mountains(L, head, H - 1, edge="t", fill="d", fade=16, gap=2, light="right", lit_dots=True, body=("/", 3))
    f = crest(head)
    grass(L, rng, 0, 46, f, "g", p=.7)
    solid(L, 8, 14 - len(TALL_LIGHT) + 1, TALL_LIGHT)
    for y in (2, 3):
        L.text(22, y, "- - - - - - - -" if y == 2 else " -  -  -  -", "y")
        L.text(0, y, "- - -" if y == 2 else " - - ", "y")
    for x, y in [(27, 15), (35, 21)]:
        solid(L, x - 1, y - 3, ["  __^_", " /____\\", " |[]|=|", " |__|_|"])
    for x, y in [(20, 19), (24, 20), (41, 27), (4, 22), (13, 26), (31, 31)]:
        L.sprite(x, y, [" ^", "/:\\", " |"], "g")
    for x, y in enumerate([28, 29, 29, 30, 31, 31, 32, 33, 33, 34, 35, 36]):
        L.text(34 + x * 2, y, "=_", "d")
    # surf, then the beach with rocks and things washed up
    for y in range(H - 7, H):
        k = y - (H - 7)
        for x in range(W):
            edge = 62 + k * 13 + 3 * math.sin(x * .31 + k)
            if x > edge - 14:
                L.put(x, y, " ", opaque=True)
                if x > edge + 4 and (x * 5 + y * 11) % 13 == 0:
                    L.put(x, y, ".·:'"[int(rng.integers(0, 4))], "y")
                elif abs(x - edge) < 4:
                    L.put(x, y, "~", "t")
                elif x <= edge - 4 and rng.random() < .4:
                    L.put(x, y, "~-"[int(rng.integers(0, 2))], "b")
    for x, y, w in [(63, 39, 6), (70, 41, 4), (57, 44, 9), (150, 45, 7), (157, 43, 3)]:
        rock(L, x, y, w, "t", "d")
    for x, y, s in [(98, 41, "(@)"), (116, 44, "*"), (126, 42, "<><"), (139, 40, "_/\\_"), (92, 45, "@"), (148, 41, "°")]:
        L.text(x, y, s, "r")
    for k in range(9):
        L.text(112 + k * 4, 45 - k // 2, ":" if k % 2 else "'", "d")
    L.sprite(128, 34, ["    _.---._", "  .'  / \\  '.", " /___/___\\___\\", "        |", "        |", "        |", "       /|\\"], "r")
    for x, y, i in [(62, 6, 0), (70, 9, 1), (55, 10, 3), (132, 12, 0), (30, 6, 1), (114, 5, 0), (47, 17, 1), (78, 16, 2)]:
        L.text(x, y, GULL[i], "t")
    return L


# ---------- cabin among the pines ----------
LODGE = spr(r"""
                    ___
                    | |
              ______|_|_______
             /''''''''''''''''\        ___
            /''''''''''''''''''\      |   |
     ______/''''''''''''''''''''\_____|___|__
    /''''''/         __         \'''''''''''''\
   /''''''/         /  \         \'''''''''''''\
  /______/         | [] |         \_____________\
   |    |___________\__/___________|          |
   |====|===========================|==========|
   |    |  .-------.     .-------.  |  .----.  |
   |[##]|  |▪▪▪|▪▪▪|  _  |▪▪▪|▪▪▪|  |  |▪▪▪▪|  |
   |[##]|  |───┼───| | | |───┼───|  |  |▪▪▪▪|  |
   |    |  |▪▪▪|▪▪▪| |o| |▪▪▪|▪▪▪|  |  '----'  |
   |    |  '-------' | | '-------'  |          |
  _|____|____________|_|____________|__________|_
 |_|__|__|__|__|__|_/___\_|__|__|__|__|__|__|__|_|
""")


@master("forest-pines-cabin")
def cabin_master(W, H):
    rng = rngs(155)
    L = Layer(W, H)
    stars(L, rng, 190, 0, 22, roles="dtd", chars="....'`+*")
    for x, y in [(20, 4), (58, 7), (146, 10), (99, 3)]:
        sparkle(L, x, y)
    L.over(moon_face(126, 18, 11, CRATERS[:6], ramp=" .:-=+*#"))
    for x, y in [(104, 12), (30, 9)]:
        L.sprite(x, y, CLOUD_M, "f")
    for base, amp, step, role, seed in [(20, 6, (10, 18), "f", 1), (26, 5, (9, 15), "f", 2)]:
        f = crest(jag(rng, W, base - amp, base + amp / 2, step))
        for x in range(W):
            yc = int(float(f(x + .5)))
            for y in range(yc, 36):
                L.put(x, y, " ", "f", opaque=True)
            L.put(x, yc, "^" if x % 2 == 0 else "'", role)
            for k in range(1, 6):
                if (x + k * 2 + seed) % 3 == 0:
                    L.put(x, yc + k, "^" if k % 2 else ":", role)
    # a wood of pines behind the house
    for row, role, hs in [(31, "f", (5, 9)), (35, "d", (7, 13))]:
        x = 2
        while x < W - 2:
            h = int(rng.integers(*hs))
            pine(L, x, row, h, role, fill=":", trunk=1, hwmax=3)
            x += int(rng.integers(4, 9))
    hill = [(-5, 36), (38, 33), (80, 35), (118, 34), (W + 5, 37)]
    mountains(L, hill, H, edge="d", fill="d", fade=9, gap=3, lit_dots=True)
    cx, base = 58, 36
    solid(L, cx, base - len(LODGE) + 1, LODGE)
    for j, row in enumerate(LODGE):
        for i, c in enumerate(row):
            if c == "▪":
                L.put(cx + i, base - len(LODGE) + 1 + j, c, "y")
    for k in range(13):
        x = cx + 21 + int(round(2.5 * math.sin(k * .8))) + k // 2
        L.text(x, base - len(LODGE) - k, "()" if k % 3 else " )", "d" if k < 6 else "f")
    for k in range(1, 4):
        L.text(cx + 20 - k, base + k, "·" + " " * (2 * k + 1) + "·", "y")
    # fence, woodpile and well
    for x in list(range(30, 56)) + list(range(108, 128)):
        L.put(x, base - 1, "┼" if x % 4 == 0 else "─", "t")
        L.put(x, base, "┴" if x % 4 == 0 else " ", "t", opaque=True)
        if x % 4 == 0:
            L.put(x, base - 2, "╷", "t")
    L.sprite(110, base + 2, ["  (@)(@)(@)", " (@)(@)(@)(@)", "(@)(@)(@)(@)(@)"], "d")
    L.sprite(40, base - 1, ["   /\\", "  /__\\", "   ||", " |=||=|", " |_[]_|", " (____)"], "t")
    # path of flat stones and the stream it crosses
    for x in range(W):
        y = int(round(41.5 + 1.2 * math.sin(x * .07)))
        for k, c in enumerate(["¯", "~", "~", "_"]):
            if y - 1 + k < H:
                L.put(x, y - 1 + k, c if k in (0, 3) else "~-  "[int(rng.integers(0, 4))], "d" if k in (0, 3) else "c", opaque=True)
    for y in range(base + 1, H):
        k = y - base
        x = cx + 21 - k // 2 + int(round(2 * math.sin(k * .9)))
        w = 3 + k
        L.text(x - w // 2, y, "(" + "_" * (w - 2) + ")", "t" if 39 < y < 44 else "d")
    for x, y in [(12, 38), (27, 39), (47, 38), (101, 39), (133, 38), (8, 44), (139, 45), (95, 45), (44, 45)]:
        L.sprite(x, y - 1, ["\\|/ ,", " \\|//"], "g")
    for x, y in [(22, 44), (100, 45), (120, 45), (32, 37)]:
        L.text(x, y - 1, ".-.", "r"); L.text(x + 1, y, "|", "t")
    for _ in range(46):
        x, y = int(rng.integers(0, W)), int(rng.integers(22, 40))
        if not L.cover[y, x]:
            L.put(x, y, "*·˙"[int(rng.integers(0, 3))], "y")
    for x, b, h in [(5, 43, 26), (16, 45, 19), (25, 42, 12), (136, 42, 17), (146, 45, 27), (155, 44, 20)]:
        pine(L, x, b - 1, h, "g", fill=":;", trunk=2)
    L.sprite(141, 30, ["{o,o}", "/)_)", " \" \""], "a")
    return L


# ---------- misty ridges ----------
@master("forest-misty-ridge")
def ridge_master(W, H):
    rng = rngs(156)
    L = Layer(W, H)
    VH = 2 * H
    stars(L, rng, 60, 0, 14, roles="dd", chars="...'`")
    L.over(sun_disc(W, H, 112, 26, 11, "y", ramp=" .:-=+*#"))
    rays(L, 112, 26, 13, 20, 22, "f", 0, 2 * math.pi)
    for x, y, a in [(16, 5, CLOUD_L), (64, 9, CLOUD_M), (124, 6, CLOUD_M), (96, 15, CLOUD_S)]:
        L.sprite(x, y, a, "f")
    F = Field(W, H)
    specs = [(.34, 9.0, .033, 1.0, "f", .16, 1.0), (.44, 8.0, .045, 2.4, "f", .22, 1.3), (.53, 8.5, .05, 4.1, "d", .28, 1.7),
             (.62, 9.0, .042, 5.5, "d", .34, 2.2), (.72, 10.0, .05, 7.7, "g", .42, 2.9), (.83, 10.0, .04, 9.1, "g", .5, 3.8),
             (.94, 8.0, .05, 3.3, "t", .55, 4.8)]
    for base, amp, fr, ph, role, k, tree in specs:
        def fn(u, base=base, amp=amp, fr=fr, ph=ph):
            return VH * base - amp * (np.sin(u * fr + ph) * .55 + np.sin(u * fr * 2.7 + ph * 1.7) * .3 + np.abs(np.sin(u * .9 + ph)) * .2)
        yy = fn(F.U)
        mist = np.clip((F.V - yy) / (9 + 5 * k), 0, 1)
        F.paint(F.V >= yy, ink=np.clip(k * (.12 + .88 * (1 - mist) ** 2.2), 0, 1), role=role)
        us = np.linspace(0, W, W * 3)
        F.paint(F.stroke(list(zip(us, fn(us))), .6), 1.0, role)
        x = 1.5
        while x < W - 1:
            y = float(fn(np.array([x]))[0])
            h = rng.uniform(.6, 1.3) * tree
            F.paint(F.poly([(x - .7 - tree * .12, y + .4), (x, y - h * 1.7), (x + .7 + tree * .12, y + .4)]), 1.0, role)
            x += rng.uniform(1.6, 3.4) + tree * .25
    # a river winding through the nearer valleys
    ts = np.linspace(0, 1, 60)
    river = [(46 + 26 * math.sin(t * 6.4) * (.3 + t) + 10 * t, VH * (.6 + .42 * t)) for t in ts]
    for i in range(len(river) - 1):
        w = .8 + 3.6 * i / len(river)
        F.erase(F.stroke(river[i:i + 2], w + 1.2))
        F.paint(F.stroke(river[i:i + 2], w) & (((F.U + F.V * 2) % 3) < 1.6), .75, "c")
    L.over(F.braille(dither=True))
    # a watchtower on the middle ridge, and mist lying in the valleys
    L.sprite(30, 17, ["    /\\", "  _/__\\_", "  |[][]|", "  '-||-'", "    ||", "   /||\\"], "t")
    for y, x0, n in [(24, 62, 26), (25, 70, 30), (30, 8, 24), (31, 16, 30), (36, 112, 34), (37, 104, 28), (18, 130, 22)]:
        for x in range(x0, min(W, x0 + n)):
            L.put(x, y, "~" if x % 8 < 2 else "-", "f")
    for x, y, i in [(52, 7, 0), (58, 9, 1), (47, 11, 0), (33, 10, 3), (140, 13, 1), (146, 11, 0), (84, 4, 1)]:
        L.text(x, y, GULL[i], "t")
    for x, b, h in [(3, 45, 20), (10, 46, 13), (152, 45, 21), (144, 46, 12), (157, 46, 15)]:
        pine(L, x, b - 1, h, "t", fill=":;", trunk=1)
    return L


# ---------- canyon ----------
ROVER = spr(r"""
   _|_
  [o_o]--.
 __|_|___|__
(o)=(o)=(o)=
""")


@master("mars-canyon")
def canyon_master(W, H):
    rng = rngs(157)
    L = Layer(W, H)
    hz = 28
    stars(L, rng, 110, 0, 13, roles="dd", chars="...'`+")
    sky_gradient(L, 3, hz, "a", ".", p0=18, p1=4)
    L.over(sun_disc(W, H, 96, 33, 9, "y", ramp=" .:-=+*#"))
    rays(L, 96, 33, 11, 18, 20, "a", 0, 2 * math.pi)
    L.over(moon_face(50, 11, 5.5, CRATERS[:3], ramp=" .:-=+*#"))
    L.over(moon_face(66, 18, 2.6, CRATERS[:1], ramp=" .:-=+*#", role="d"))
    for y, x0, n in [(10, 104, 30), (13, 116, 26), (16, 28, 20), (8, 72, 16)]:
        for x in range(x0, x0 + n):
            L.put(x, y, "~" if x % 6 < 2 else "-", "a" if y % 2 else "f")
    far = mesa_pts(rng, W, 17, 22, hz, 8, 20, (3, 9), 2)
    mountains(L, far, hz, edge="f", fill="f", fade=6, gap=4, strata=2)
    mid = mesa_pts(rng, W, 21, 27, hz + 3, 14, 30, (5, 13), 2.5)
    mountains(L, mid, hz + 5, edge="d", fill="a", fade=10, gap=3, strata=3, light="right")
    # an arch of rock left by the river
    solid(L, 104, 25, spr(r"""
      _.--""--._
   .-' -- --  - '-.
  / - .-''''-.  -- \
 | --/        \ -  |
 |- |          | --|
 | -|          |-  |
_|__|          |___|_
"""))
    left = [(-6, H + 3), (-4, 8), (6, 7), (10, 12), (17, 11), (22, 20), (27, 21), (31, 30), (37, 33), (44, H + 5)]
    right = [(120, H + 5), (127, 33), (130, 24), (136, 23), (139, 14), (152, 13), (155, 17), (W + 3, 16), (W + 5, H + 5)]
    mountains(L, left, H - 4, edge="t", fill="a", fade=30, gap=2, strata=3, light="right")
    mountains(L, right, H - 4, edge="t", fill="a", fade=30, gap=2, strata=3, light="right")
    for pts, x0, x1 in [(left, 0, 40), (right, 124, W)]:
        f = crest(pts)
        for x in range(x0, x1):
            y = int(f(x)) + 12 + int(round(math.sin(x * .45)))
            if y < H and x % 9:
                L.put(x, y, "=", "r")
    # the floor: dry bed, cracks, boulders, tracks, the outpost and its rover
    for y in range(hz + 6, H):
        k = (y - hz) / (H - hz)
        for x in range(34, 128):
            if not L.cover[y, x] and (x * 7 + y * 13) % int(13 - 8 * k) == 0:
                L.put(x, y, "." if k < .55 else ":", "a", opaque=False)
    for y in range(hz + 8, H):
        k = y - hz - 8
        xc = 72 + 14 * math.sin(k * .55) - k * 1.4
        w = 1 + k * .7
        L.put(int(xc - w), y, "\\" if math.cos(k * .55) > .25 else "/", "d")
        L.put(int(xc + w), y, "\\" if math.cos(k * .55) > .25 else "/", "d")
        for x in range(int(xc - w) + 1, int(xc + w)):
            L.put(x, y, "~" if (x + y * 3) % 11 == 0 else " ", "r", opaque=True)
    solid(L, 46, 33, spr(r"""
          _|_
       .-'-|-'-.        __
     .'  |  |  '.    .-'  '-.
    /____|__|____\==/___|____\
    |  [] [] [] |    |  [ ]  |
    |___________|____|__|_|__|
"""))
    for x in (52, 55, 58, 70):
        L.put(x, 37, "▪", "y")
    L.sprite(92, 37, ROVER, "t")
    for k in range(10):
        L.text(105 + k * 3, 41 + k // 3, "::", "d")
    for x, y, w in [(36, 44, 8), (48, 41, 4), (112, 39, 6), (100, 45, 9), (58, 45, 3), (118, 44, 4), (40, 37, 3), (86, 34, 3)]:
        rock(L, x, y, w, "t" if w > 5 else "d")
    for x, y in [(86, 30), (30, 36)]:
        for k in range(7):
            L.text(x - k // 2 + (k % 2), y - k, "(" + " " * (k // 2) + ")", "f")
    for x0 in (14, 146):
        for y in range(H - 3, H):
            for x in range(x0 - 12, x0 + 12):
                if (x + y) % 3 == 0:
                    L.put(x, y, ".", "d", opaque=False)
        rock(L, x0, H - 1, 9, "t")
    return L


# ---------- river valley ----------
FARM = spr(r"""
     __[]_
    /     \
   /_______\
   | [] [] |
   |  _    |
   |_|_|___|
""")
CHAPEL = spr(r"""
    +
   /_\
   |o|___
  /| |   \
 /_|_|____\
 |  _  [] |
 |_|_|____|
""")
MILL = spr(r"""
 \\      //
  \\    //
   \\  //
     @@
   //  \\
  //_||_\\
 //|    |\\
   | [] |
   |  _ |
  /__|_|_\
""")


@master("organic-river-valley")
def valley_master(W, H):
    rng = rngs(158)
    L = Layer(W, H)
    VH = 2 * H
    sky_gradient(L, 0, 20, "y", ".", p0=17, p1=7)
    L.over(sun_disc(W, H, 126, 15, 9, "y", ramp=" .:-=+*#"))
    rays(L, 126, 15, 11, 17, 18, "y", 0, 2 * math.pi)
    for x, y, a in [(12, 2, CLOUD_L), (48, 6, CLOUD_M), (80, 1, CLOUD_M), (100, 9, CLOUD_S), (142, 12, CLOUD_S), (6, 11, CLOUD_S)]:
        L.sprite(x, y, a, "d" if a is not CLOUD_S else "f")
    far = [(-5, 20), (12, 14), (24, 19), (40, 12), (58, 21), (74, 16), (92, 22), (112, 17), (131, 21), (148, 13), (W + 5, 19)]
    mountains(L, far, 27, edge="d", fill="f", fade=7, gap=3, snow=16)
    F = Field(W, H)

    def hill(a, b, ph, fr):
        return lambda u: VH * a + VH * b * (np.sin(u * fr + ph) * .6 + np.sin(u * fr * 2.3 + ph * 2) * .25)
    patch = np.floor(fbm(F.U * .09, F.V * .2, 4, 3) * 5) / 5.0
    for a, b, ph, fr, role, k in [(.50, .06, 1.0, .05, "f", .42), (.60, .07, 2.5, .038, "d", .52), (.74, .06, 4.0, .033, "g", .68)]:
        fn = hill(a, b, ph, fr)
        yy = fn(F.U)
        furrow = ((F.U + (F.V - yy) * (1.6 if role == "d" else -1.2)) % 7 < 2.2) & (patch > .4)
        ink = np.clip(k * (.3 + 1.1 * patch) * (1 - .3 * np.clip((F.V - yy) / 18, 0, 1)), 0, 1)
        F.paint(F.V >= yy, ink=np.where(furrow, ink * .2, ink), role=role)
        us = np.linspace(0, W, 320)
        F.paint(F.stroke(list(zip(us, fn(us))), .55), 1.0, role)
    L.over(F.braille(dither=True))
    # the river winds toward the viewer and passes under a stone bridge
    top = 24
    for y in range(top, H):
        t = (y - top) / (H - top)
        xc = 72 + 30 * math.sin(t * 5.6 + .5) * (.2 + t) - 6 * t
        w = 1 + 19 * t ** 1.4
        for x in range(int(xc - w), int(xc + w) + 1):
            flow = (x + y * 2 + int(3 * math.sin(x * .2))) % 7
            L.put(x, y, "~" if flow < 3 else "-" if flow < 5 else " ", "b" if (x * 7 + y) % 5 else "c", opaque=True)
        L.put(int(xc - w) - 1, y, "," if y % 2 else ";", "g"); L.put(int(xc + w) + 1, y, "," if y % 2 else ";", "g")
        if y == 35:
            bx0, bx1 = int(xc - w) - 6, int(xc + w) + 6
    L.hline(bx0, bx1, 33, "┬", "t")
    for x in range(bx0, bx1 + 1):
        L.put(x, 34, "═", "t", opaque=True)
        L.put(x, 35, " ╭──╮ "[(x - bx0) % 6] if (x - bx0) % 6 else "█", "t", opaque=True)
        L.put(x, 36, "│    │"[(x - bx0) % 6] if (x - bx0) % 6 else "█", "t", opaque=True)
    # village, mill and farms
    for x, y, sprite in [(96, 23, CHAPEL), (84, 25, FARM), (110, 25, FARM), (14, 28, FARM), (27, 30, FARM), (134, 30, FARM)]:
        solid(L, x, y, sprite)
    solid(L, 142, 17, MILL)
    for x, y in [(96, 30), (101, 29), (122, 30), (78, 29)]:
        pine(L, x, y, 4, "g", trunk=1)
    # an orchard in rows, a fenced meadow with sheep, hay
    for row in range(3):
        for i in range(6):
            x, y = 4 + i * 8 + row * 3, 37 + row * 3
            L.sprite(x - 2, y - 1, [" .--.", "(o:o:)", "  ||"], "g")
            L.put(x + (row % 2), y, "o", "r")
    for x in range(100, W):
        L.put(x, 38, "┼" if x % 5 == 0 else "-", "d", opaque=True)
    for x, y in [(106, 40), (118, 42), (130, 40), (142, 43), (113, 44), (151, 40)]:
        L.sprite(x, y, [" .-~~-.o", "(_____)\"", "  \" \""], "t")
    for x, y in [(125, 44), (136, 44), (154, 44)]:
        L.sprite(x, y, [" .---.", "(_@___)"], "y")
    for x, y, s in [(58, 8, 0), (64, 11, 1), (40, 3, 3), (110, 5, 0), (33, 13, 1)]:
        L.text(x, y, GULL[s], "t")
    for x, seed in [(48, 5), (8, 8)]:
        tree_round(L, x, 32, 9, 6, "g", seed=seed, trunk_role="d")
    return L


# ---------- ocean wave ----------
@master("ocean-wave")
def ocean_master(W, H):
    rng = rngs(159)
    L = Layer(W, H)
    VH = 2 * H
    u = lambda x: x * W / 72.0
    v = lambda y: y * VH / 44.0
    hz = 17
    stars(L, rng, 70, 0, 12, roles="dd", chars="..'`")
    L.over(moon_face(134, 15, 10, CRATERS[:6], ramp=" .:-=+*#"))
    for x, y, a in [(10, 3, CLOUD_L), (40, 8, CLOUD_S), (108, 4, CLOUD_M), (146, 12, CLOUD_S)]:
        L.sprite(x, y, a, "f")
    for x in range(W):
        L.put(x, hz, "_" if x % 3 else "-", "f", opaque=False)
    sea(L, hz + 1, 27, rng, "d", glint_x=134, glint_role="t", spread=10)
    L.sprite(18, hz - 9, spr(r"""
          |~
      )___)___)
     )____)____)
    )_____)_____)_
   ____|____|____|__
 --\   o  o  o  o /---
    \___________ _/
"""), "t")
    F = Field(W, H)

    def wave(sx, sy, ox, oy, lines):
        """one curling wave of the large picture, scaled by sx, sy and moved"""
        p = lambda x, y: (ox + u(x) * sx, oy + v(y) * sy)
        top = (bez(p(0, 30), p(14, 28), p(26, 20), p(36, 11)) + bez(p(36, 11), p(42, 6), p(52, 5), p(58, 10))[1:]
               + bez(p(58, 10), p(63, 14), p(62, 22), p(55, 24))[1:])
        hollow = bez(p(55, 24), p(50, 20), p(44, 21), p(42, 28)) + bez(p(42, 28), p(40, 34), p(34, 40), p(24, 46))[1:]
        body = F.poly(top + hollow + [p(0, 46)])
        F.erase(body)
        F.paint(body, .42, "c")
        step = v(2.6) * sy * 6 / lines
        for k in range(1, lines + 1):
            pts = [(x + k * .6, y + k * step) for x, y in top[:74]]
            F.paint(F.stroke(pts, .45) & body, .95 - .55 * k / lines, "c" if k % 3 else "t" if k < 5 else "d")
        for k in range(1, 6):
            pts = [(x - k * 1.7 * sx, y + k * 1.5 * sy) for x, y in hollow]
            F.paint(F.stroke(pts, .4) & body, .7 - .08 * k, "d" if k % 2 else "c")
        F.paint(F.stroke(top, 1.5), 1.0, "t")
        F.paint(F.stroke(hollow, 1.0), 1.0, "t")
        # claws of foam that curl off the lip
        for k in range(9):
            x, y = top[int(len(top) * (.66 + .037 * k))]
            r = (2.6 - k * .18) * sx
            claw = [(x + r * math.cos(a) * (1 - .12 * a), y + r * math.sin(a) * (1 - .12 * a)) for a in np.linspace(-1.6, 3.0, 20)]
            F.paint(F.stroke(claw, .55), 1.0, "t")
        for _ in range(int(560 * sx * sy)):
            t = rng.random()
            x, y = top[int(t * (len(top) - 1))]
            x += rng.normal(1.0, 3.0 * sx); y += rng.normal(1.0, 3.2) * (1 if t > .5 else .4) - (2.5 if t > .55 else 0)
            F.paint(F.disc(x, y, rng.uniform(.22, .5)), 1.0, "t")

    wave(.44, .5, 92, VH * .34, 5)
    wave(.92, .96, -3, 2, 11)
    # rows of near swell, each with its own foam
    for k in range(9):
        y0 = VH * .66 + k * 3.7
        xs = np.linspace(0, W, W * 3)
        ys = y0 + (1.0 + k * .22) * np.sin(xs * (.24 - .012 * k) + k * 2.1)
        under = F.stroke(list(zip(xs, ys)), .45) & (F.U > 40 + 4 * math.sin(k * 2.0))
        F.paint(under, .55 + .05 * k, "c" if k % 2 else "d")
        for i in range(7 + k):
            x = rng.uniform(52, W - 4)
            y = float(np.interp(x, xs, ys))
            F.paint(F.stroke([(x, y), (x + 1.5, y - 1.3), (x + 3.2, y - .6)], .5), 1.0, "t")
    L.over(F.braille(dither=False))
    for x, y, i in [(56, 5, 0), (62, 8, 1), (100, 9, 2), (116, 13, 0), (8, 12, 1), (94, 3, 0)]:
        L.text(x, y, GULL[i], "t")
    for x, y, w in [(150, 45, 9), (141, 45, 5)]:
        rock(L, x, y, w, "t", "d")
    L.sprite(150, 34, ["   _^_", "  |ooo|", "  |___|", "  /   \\", " /_[]__\\"], "t")
    return L
