"""Moving scenes. fn(W, H, f) draws frame f of FRAMES; everything in it is back where it began after
FRAMES frames, so that the loop has no seam. Speeds are therefore such that what repeats every `d`
cells moves by a multiple of `d` in one loop."""
import math
from build import live
from kit import rngs
from lib import Layer

FRAMES = 40
MS = 150


def wave(phase):
    return math.sin(2 * math.pi * phase)


# ---------- aquarium ----------
FISH = {
    "big": ("><(((°>", "<°)))><", "aaaaata", "ataaaaa"),
    "mid": ("><((°>", "<°))><", "yyyyty", "ytyyyy"),
    "tiny": (">°>", "<°<", "ctc", "ctc"),
}


def swim(L, f, kind, y, every, step, start, right=True):
    """fish `every` cells apart that move one cell in `step` frames"""
    name = FISH[kind]
    body, roles = (name[0], name[2]) if right else (name[1], name[3])
    gone = f // step
    assert (FRAMES // step) % every == 0
    for k in range(-1, L.W // every + 2):
        x = start + k * every + (gone if right else -gone)
        for i, c in enumerate(body):
            L.put(x + i, y, c, roles[i])


def aquarium(W, H, f):
    """fish, bubbles and kelp under a moving surface"""
    L = Layer(W, H)
    small = W < 50
    ripple = "~~~--~~~-~"
    for x in range(W):
        L.put(x, 0, ripple[(x + f // 2) % 10], "c")
        if (x * 7 + 3) % 5 == 0:
            L.put(x, 1, "'" if (x + f // 4) % 2 else "`", "d")
    # sand, and what lies on it
    for x in range(W):
        L.put(x, H - 1, "_.:.,_..:,"[(x * 3 + x // 7) % 10], "y")
    # kelp sways from the ground up
    beds = [(3, 7), (5, 4), (29, 6)] if small else [(4, 13), (7, 9), (10, 6), (40, 8), (43, 11), (66, 14), (69, 8)]
    for i, (x, tall) in enumerate(beds):
        for k in range(min(tall, H - 3)):
            s = wave(f / FRAMES - k / 9 + i * .3) * min(1, k / 3)
            L.put(x + round(s * .8), H - 2 - k, ")" if s > 0 else "(", "g")
    if small:
        L.sprite(15, H - 3, ["  _/\\_", " /_[]_\\"], "d")
    else:
        L.sprite(20, H - 6, [" _   _   _", "| |_| |_| |", "|  _   _  |", "| |_| |_| |", "|____^____|"], "d")
        L.sprite(52, H - 2, [".-*-."], "m")
    # bubbles: two in a column, ten rows apart, 20 rows in a loop
    for x, off in ([(12, 0), (26, 4)] if small else [(16, 0), (35, 6), (49, 3), (61, 8)]):
        for k in range(-1, H // 10 + 2):
            y = H - 3 + off - k * 10 - f // 2
            if 1 < y < H - 2:
                near = (H - y) / H
                sway = round(wave(y / 10) * .9)
                L.put(x + sway, y, "." if near < .3 else "o" if near < .65 else "°", "t")
    if small:
        swim(L, f, "big", 4, 40, 1, 2)
        swim(L, f, "mid", 6, 20, 2, 14, right=False)
        swim(L, f, "tiny", 3, 20, 2, 9)
    else:
        swim(L, f, "big", 5, 40, 1, 6)
        swim(L, f, "big", 13, 40, 1, 30, right=False)
        swim(L, f, "mid", 9, 40, 1, 20, right=False)
        swim(L, f, "mid", 15, 20, 2, 3)
        swim(L, f, "tiny", 3, 20, 2, 15, right=False)
        swim(L, f, "tiny", 11, 20, 2, 8)
        swim(L, f, "tiny", 12, 20, 2, 5)
    return L


# ---------- rain ----------
def rainy_city(W, H, f):
    """rain on a street at night: windows go on and off, cars pass"""
    L = Layer(W, H)
    rng = rngs(21)
    small = W < 50
    road = H - 2

    def rain(rows, roles, ch, chance, seed):
        r = rngs(seed)
        for x in range(W):
            hit, off = r.random() < chance, int(r.integers(0, 40))
            every = (8, 10, 20)[int(r.integers(0, 3))]
            if hit:
                for y in range(road):
                    if (y - f * rows + off) % every == 0 and L.ch[y, x] == " ":
                        L.put(x, y, ch, roles)

    rain(1, "f", "'", .8, 5)
    # houses, the far ones first
    homes = ([(0, 5, 8), (9, 7, 9), (19, 4, 7), (27, 6, 7)] if small else
             [(0, 10, 11), (12, 14, 9), (22, 8, 13), (36, 16, 10), (47, 11, 12), (60, 13, 12)])
    for i, (x, tall, wide) in enumerate(homes):
        top = road - tall
        L.clear(x, top, x + wide - 1, road - 1)
        L.hline(x, x + wide - 1, top, "▁" if i % 2 else "─", "d")
        L.vline(x, top + 1, road - 1, "│", "d")
        L.vline(x + wide - 1, top + 1, road - 1, "│", "d")
        if tall > 12:
            L.vline(x + wide // 2, top - 2, top - 1, "|", "d")
            L.put(x + wide // 2, top - 3, "•" if (f // 10) % 2 else "·", "r")
        for y in range(top + 2, road - 2, 2):
            for wx in range(x + 2, x + wide - 2, 3):
                kind, start = rng.random(), int(rng.integers(0, FRAMES))
                lit = kind < .3 or (kind < .55 and (f - start) % FRAMES < FRAMES // 2)
                L.put(wx, y, "▪" if lit else "·", ("y" if kind < .45 else "a") if lit else "f")
    # a café that is open
    x, _, wide = homes[1] if small else homes[3]
    L.text(x + 1, road - 2, "café".center(wide - 2), "a")
    rain(2, "d", "¦", .22 if small else .16, 9)
    # cars both ways, forty cells apart
    for x in range(W):
        wet = (x * 5 + f // 4) % 9
        L.put(x, road, "_", "d")
        L.put(x, road + 1, "~" if wet == 0 else "-" if wet == 4 else " ", "d")
    for k in range(-1, W // 40 + 2):
        car = k * 40 + f
        for i, c in enumerate("_/¯\\_"):
            L.put(car + i, road - 1, c, "t")
        for i, c in enumerate("o___o="):
            L.put(car + i, road, c, "y" if c == "=" else "t")
    return L


# ---------- lighthouse ----------
def lighthouse(W, H, f):
    """a lighthouse whose light turns over a moving sea"""
    L = Layer(W, H)
    rng = rngs(33)
    small = W < 50
    sea = H - (4 if small else 7)
    for _ in range(W * sea // (22 if small else 26)):
        x, y, start = int(rng.integers(0, W)), int(rng.integers(0, sea - 1)), int(rng.integers(0, FRAMES))
        glow = wave((f + start) / FRAMES * 2)
        L.put(x, y, "*" if glow > .8 else "+" if glow > .45 else "." if glow > -.6 else "·", "t" if glow > .45 else "d")
    # the light: two beams that turn, shorter as they point at us or away
    lamp = 26 if small else 54
    top = 2 if small else 4
    turn = math.cos(2 * math.pi * f / FRAMES)
    reach = abs(turn) * (24 if small else 52)
    for side in (-1, 1):
        for d in range(2, int(reach) + 1):
            spread = d / (14 if small else 13)
            for y in range(max(0, round(top - spread)), min(sea - 1, round(top + spread)) + 1):
                faint = d > reach * .6
                L.put(lamp + side * d, y, "-" if faint else "=", "y" if not faint else "d")
    # the tower on its rock
    glow = "#" if abs(turn) < .35 else "o"
    if small:
        rows = [" _^_ ", " |%s| " % glow, "/___\\", " | | ", " |=| ", " | | "]
        roles = ["  t  ", " tyt ", "ttttt", " t t ", " trt ", " t t "]
        L.sprite(lamp - 2, top - 1, rows, "t", roles, opaque_space=False)
    else:
        rows = ["   _^_   ", "  |%s|  " % (glow * 3), " /_____\\ ", "  |   |  ", "  |===|  ", "  |   |  ",
                "  | n |  ", " /=====\\ ", " |     | ", " |  n  | ", "/=======\\", "|   _   |"]
        roles = ["   ttt   ", "  tyyyt  ", " ttttttt ", "  t   t  ", "  trrrt  ", "  t   t  ",
                 "  t d t  ", " trrrrrt ", " t     t ", " t  d  t ", "trrrrrrrt", "t   d   t"]
        L.clear(lamp - 2, top - 1, lamp + 2, top + 5)
        L.clear(lamp - 3, top + 6, lamp + 3, top + 10)
        L.sprite(lamp - 4, top - 1, rows, "t", roles)
    rock = sea
    half = 6 if small else 11
    for x in range(lamp - half, lamp + half + 1):
        edge = half - abs(x - lamp)
        L.put(x, rock - 1 if edge > 3 and L.ch[rock - 1, min(x, W - 1)] == " " else rock, "_", "d")
        if edge > 1:
            L.put(x, rock, "^" if x % 4 else ".", "d")
    # the sea: each row has its own pace, and swells against the row before
    for k, y in enumerate(range(sea + 1, H)):
        pattern = ["~  -~ -   ", "-~~  -    ~~  -     ", "~~-   ~~~   -~~     ", "~   --~~~   "[:10]][k % 4]
        step = (2, 2, 1, 2)[k % 4]
        for x in range(W):
            c = pattern[(x + (f // step) * (1 if k % 2 else -1)) % len(pattern)]
            L.put(x, y, c, "c" if c == "~" else "b")
    # a small boat that rides the swell
    if small:
        L.sprite(6, sea - 1 + (1 if wave(f / FRAMES * 2) > 0 else 0), [" |\\", "\\_/"], "t")
    else:
        bob = 1 if wave(f / FRAMES * 2) > 0 else 0
        L.clear(12, sea + 1 + bob, 19, sea + 1 + bob)
        L.clear(15, sea - 3 + bob, 18, sea - 1 + bob)
        L.sprite(12, sea - 3 + bob, ["   |\\", "   | \\", "   |__\\", "\\__|___/"], "t")
    return L


for size, dims, end in (("large", None, ""), ("small", None, "-small")):
    fall = lambda name: name + "-small" if size == "large" else None
    live("aquarium" + end, "Aquarium", "neutral", size, "line-drawing", fallback=fall("aquarium"), bg="any",
         note="Fish, bubbles and kelp.", frames=FRAMES, ms=MS)(aquarium)
    live("rainy-city" + end, "Rainy city", "midnight", size, "line-drawing", fallback=fall("rainy-city"),
         note="Rain on a street, windows and passing cars.", frames=FRAMES, ms=MS)(rainy_city)
    live("lighthouse" + end, "Lighthouse", "neutral", size, "line-drawing", fallback=fall("lighthouse"),
         note="A turning light over a moving sea.", frames=FRAMES, ms=MS)(lighthouse)
