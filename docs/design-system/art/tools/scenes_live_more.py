"""More moving scenes, drawn like those of scenes_live.py: fn(W, H, f), a loop of FRAMES frames
with no seam, so everything moves a whole number of times, or a whole number of periods, per loop."""
import math
from build import live
from kit import rngs
from lib import Layer, ridge
from scenes_live import FRAMES, MS, wave


def register(id, name, note, fn):
    """the large piece and its small one, which is its fallback"""
    for size, end in (("large", ""), ("small", "-small")):
        live(id + end, name, "neutral", size, "line-drawing", fallback=id + "-small" if not end else None,
             bg="any", note=note, frames=FRAMES, ms=MS)(fn)


def twinkle(L, f, seed, count, rows, keep=lambda x, y: True):
    """still stars that brighten and dim, each once a loop"""
    rng = rngs(seed)
    for _ in range(count):
        x, y, start = int(rng.integers(0, L.W)), int(rng.integers(0, rows)), int(rng.integers(0, FRAMES))
        glow = wave((f + start) / FRAMES)
        if keep(x, y) and L.ch[y, x] == " ":
            L.put(x, y, "+" if glow > .9 else "." if glow > -.3 else "·", "t" if glow > .9 else "d")


# ---------- campfire ----------
def pine(L, x, base, tiers, role):
    """a fir standing on row `base`, its middle between columns x and x + 1"""
    y = base - tiers * 2 - 1
    for t in range(tiers):
        for half, row in ((t, "/" + " " * (t * 2) + "\\"), (t + 1, None)):
            if row is None:
                row = "/" + "_" * t + "  " + "_" * t + "\\"
            L.clear(x - half, y, x + half + 1, y)
            L.text(x - half, y, row, role)
            y += 1
    L.text(x, y, "||", role)


def flames(L, f, cx, base, tongues, role):
    """tongues of fire that stand on row `base`: (offset, half width, height, flickers a loop, phase)"""
    cells = set()
    for off, half, tall, turns, phase in tongues:
        h = tall * (1 + .22 * wave(turns * f / FRAMES + phase))
        lean = tall * .2 * wave((turns - 4) * f / FRAMES + phase * 2)
        for k in range(math.ceil(h)):
            t = k / h
            wide = half * (1 - t) ** .75 * (.8 if k == 0 else 1)
            mid = cx + off + lean * t * t
            for x in range(math.ceil(mid - wide), math.floor(mid + wide) + 1):
                cells.add((x, k))
    for x, k in cells:
        left, right = (x - 1, k) not in cells, (x + 1, k) not in cells
        above = (x, k + 1) not in cells
        if left and right:
            ch = "^" if above else ("(" if (x + k + f) % 2 else ")")
        elif left:
            ch = "/" if above else "("
        elif right:
            ch = "\\" if above else ")"
        else:
            ch = " "
        L.put(x, base - k, ch, role)


def campfire(W, H, f):
    """a fire that flickers and throws sparks, by a tent under the firs"""
    L = Layer(W, H)
    small = W < 50
    cx = 14 if small else 33
    ground = H - (2 if small else 3)
    twinkle(L, f, 7, 14 if small else 46, ground - (6 if small else 11))
    if small:
        L.sprite(27, 0, [" _", "( (", " `'"], "y")
        for x, tiers in ((2, 3), (7, 2), (31, 2)):
            pine(L, x, ground - 1, tiers, "g")
    else:
        L.sprite(56, 1, ["   _.._", " .' .-'", "/  /", "|  |", "\\  '.__.'", " '.__.'"], "y")
        for x, tiers in ((15, 3), (21, 2), (44, 2), (69, 3)):
            pine(L, x, ground - 2, tiers, "f")
        for x, tiers in ((5, 5), (11, 3), (65, 4)):
            pine(L, x, ground - 1, tiers, "g")
    # the ground
    for x in range(W):
        L.put(x, ground, "_..__,_._.__"[(x * 5 + x // 11) % 12], "d")
    # the tent, its door open
    if small:
        tent = ["    /\\", "   /  \\", "  / /\\ \\", " /_/__\\_\\"]
        L.sprite(20, ground - 3, tent, "t", opaque_space=False)
    else:
        tent = ["        /\\", "       /  \\", "      / /\\ \\", "     / /  \\ \\", "    / /    \\ \\",
                "   / /      \\ \\", "  /_/________\\_\\"]
        L.clear(49, ground - 1, 60, ground - 1)
        L.sprite(46, ground - 6, tent, "t")
    # the fire on its logs
    if small:
        outer = [(-2, 1.6, 3.4, 9, .1), (0, 2.6, 5.2, 7, .55), (2, 1.5, 3.2, 11, .8)]
        inner = [(0, 1.2, 2.6, 13, .3)]
    else:
        outer = [(-4, 2.6, 5.6, 9, .1), (0, 4.6, 9.2, 7, .55), (4, 2.6, 5.2, 11, .8)]
        inner = [(-1, 2.4, 4.8, 13, .3), (2, 1.4, 3.2, 17, .7)]
    base = ground - (2 if small else 3)
    flames(L, f, cx, base, outer, "r")
    flames(L, f, cx, base, inner, "y")
    if small:
        L.text(cx - 5, ground - 1, "(@)==><==(@)", "y")
        L.text(cx - 6, ground, "oOo_oOOo_oOo_o", "d")
    else:
        L.text(cx - 8, ground - 2, "(@)==._      _.==(@)", "y")
        L.text(cx - 8, ground - 1, "(@)=='  `==='  `==(@)", "y")
        L.text(cx - 11, ground, "_oOo.oOOo_oOo_oOOo.oOo_", "d")
    # sparks: each climbs once or twice a loop, swaying, and goes out near the top
    rise = base - (3 if small else 5)
    for i, (off, start, turns) in enumerate(
            [(-1, 2, 2), (2, 17, 2), (0, 29, 1)] if small else
            [(-3, 0, 2), (2, 7, 2), (-1, 13, 1), (4, 22, 2), (0, 31, 1), (-2, 35, 2)]):
        a = ((f + start) * turns % FRAMES) / FRAMES
        y = base - (3 if small else 6) - round(a * rise)
        x = cx + off + round(wave(a * 1.5 + i / 5) * (1 + a))
        if y >= 0 and a < .85 and L.ch[y, x] == " ":
            L.put(x, y, "*" if a < .3 else "'" if a < .6 else ".", "y" if a < .55 else "r")
    return L


register("campfire", "Campfire", "Flickering flames and rising sparks by a tent.", campfire)


# ---------- night train ----------
# the engine faces right; y marks what is lit
ENGINE = (["  ______   |_| ", "  |[][]|___| |_ ", " _|    |______)>", "  (O)(O) (o)(o)\\"],
          ["  tttttt   ttt ", "  tyyyyttttt tt ", " tt    tttttttty", "  tttttttttttttt"])
CAR = ([" ___________ ", "|[] [] [] []|", "|___________|", "  (o)   (o)  "],
       [" ttttttttttt ", "tyy yy yy yyt", "ttttttttttttt", "  ttt   ttt  "])
SHORT_CAR = ([" _______ ", "|[] [] []|", "|_______|", " (o) (o) "],
             [" ttttttt ", "tyy yy yyt", "ttttttttt", " ttt ttt "])


def night_train(W, H, f):
    """a lit train crosses a bridge under the moon, then comes round again"""
    L = Layer(W, H)
    small = W < 50
    deck = 8 if small else 15
    speed = 2 if small else 3
    twinkle(L, f, 12, 12 if small else 42, deck - (4 if small else 5))
    moon = 24 if small else 53
    if small:
        L.clear(moon - 1, 0, moon + 6, 2)
        L.sprite(moon, 0, [" .--.", "(    )", " `--'"], "y")
    else:
        L.clear(moon - 1, 1, moon + 10, 5)
        L.sprite(moon, 1, ["   _..._", " .'  .  `.", " :     o :", " `. o   .'", "   `---'"], "y")
        # hills far off
        ridge(L, lambda x: 9.4 + 1.5 * math.sin(x / 8.5) + .7 * math.sin(x / 3.7 + 2), 0, W, "f")
    # the bridge: a deck on arches, one arch every twelve columns
    arch = ["||.-''''''-.", "||/        \\", "||          ", "||          "]
    for x in range(W):
        L.put(x, deck, "=", "t")
        for k, row in enumerate(arch[:2 if small else 4]):
            L.put(x, deck + 1 + k, row[(x + (2 if small else 0)) % 12], "d")
    # water, and the moon on it
    for k, y in enumerate(range(deck + (3 if small else 5), H)):
        pattern = ("~  -   ~    -    ", "  -    ~   -   ~    ~   ")[k % 2]
        for x in range(W):
            if L.ch[y, x] == " ":
                L.put(x, y, pattern[(x + (f * len(pattern) // FRAMES) * (1 if k % 2 else -1)) % len(pattern)], "b")
        glint = 1 if wave(f / FRAMES * 4 + k / 3) > 0 else 0
        wide = 2 + k % 2 + glint
        for x in range(moon + (2 if small else 5) - wide, moon + (3 if small else 6) + wide):
            L.put(x, y, "-" if (x + glint) % 2 else "=", "y")
    # the train: engine and carriages, gone past the edge before it shows again
    cars = [SHORT_CAR] if small else [CAR, CAR]
    long = sum(len(c[0][0]) for c in cars) + len(ENGINE[0][0])
    period = speed * FRAMES
    assert period >= W + long
    front = lambda frame: ((W + long) // 2 + speed * (frame % FRAMES)) % period
    top = deck - 4
    x = front(f) - long
    for i, (rows, roles) in enumerate(cars + [ENGINE]):
        for j, row in enumerate(rows):
            for k, c in enumerate(row):
                # opaque between the first and last mark of a row, so nothing shows through the train
                if len(row) - len(row.lstrip()) <= k < len(row.rstrip()):
                    L.put(x + k, top + j, c, roles[j][k] if c != " " else ".")
        x += len(rows[0])
    # smoke: a puff every other frame, left where it was made, rising and thinning
    puffs = ["o", "O", "()", "(_)", "( )", "~ ~", "' .", "."]
    funnel = len(ENGINE[0][0]) - 4
    for age in range(len(puffs) - (3 if small else 0)):
        born = f - age
        if born % 2:
            continue
        at = front(born) - len(ENGINE[0][0]) + funnel - age // 2
        y = top - 1 - (age + 1) // 2
        for k, c in enumerate(puffs[age]):
            if c != " " and y >= 0 and 0 <= at + k < W:
                L.put(at + k, y, c, "t" if age < 3 else "d" if age < 6 else "f")
    return L


register("night-train", "Night train", "A lit train crosses a bridge under the moon.", night_train)


# ---------- windmill ----------
def sails(L, f, hx, hy, long, wide):
    """four sails that turn a quarter each half loop, so twice a loop they look as they began"""
    turn = .42 + math.pi / 2 * (f % (FRAMES // 2)) / (FRAMES // 2)
    arms = [(math.cos(turn + k * math.pi / 2), math.sin(turn + k * math.pi / 2)) for k in range(4)]
    for y in range(L.H):
        for x in range(L.W):
            # in half rows, as lib.py counts: a column is one unit, a row two
            du, dv = x - hx, (y - hy) * 2
            for cos, sin in arms:
                along, across = du * cos + dv * sin, dv * cos - du * sin
                if 0 < along <= long and abs(across) <= max(.5 * abs(sin), abs(cos)):
                    L.put(x, y, "▒", "t")
                    break
                if long * .28 <= along <= long and 0 < across <= wide:
                    L.put(x, y, "░", "d")
    L.put(hx, hy, "@", "a")


def windmill(W, H, f):
    """sails turning over a meadow, the grass and clouds stirring"""
    L = Layer(W, H)
    small = W < 50
    hx, hy = (17, 4) if small else (34, 8)
    ground = H - (2 if small else 3)
    drift = round(wave(f / FRAMES) * (1 if small else 2))
    if small:
        L.sprite(2 + drift, 1, ["  .-.", "(___)_)"], "d")
        L.sprite(26 - drift, 3, [" _.._", "(____)"], "f")
    else:
        L.sprite(5 + drift, 2, ["     .--.", "  .-(    ).", " (___.__)__)"], "d")
        L.sprite(55 - drift, 4, ["    _ _", "  _( ` )_", " (__(_)__)"], "d")
        L.sprite(61 + drift, 0, [" .-~~-.", "(______)"], "f")
        ridge(L, lambda x: 16.6 - 1.8 * math.sin(x / 11 + 1), 0, W, "f")
    # the tower: a cap and walls that widen to the ground
    top = hy + 1
    for y in range(top, ground):
        half = (2 if small else 4) + (y - top) // (2 if small else 3)
        L.clear(hx - half, y, hx + half, y)
        step = y > top and (y - top) % (2 if small else 3) == 0
        L.put(hx - half, y, "/" if step else "|", "t")
        L.put(hx + half, y, "\\" if step else "|", "t")
    if small:
        L.text(hx - 2, hy, "/   \\", "r")
        L.text(hx - 1, ground - 1, "|#|", "y")
    else:
        L.text(hx - 4, hy - 1, "_.---._", "r")
        L.text(hx - 4, hy, "/     \\", "r")
        L.text(hx - 3, top, "-------", "r")
        L.text(hx - 1, top + 3, "[#]", "y")
        L.text(hx - 2, ground - 3, " ___ ", "t")
        L.text(hx - 2, ground - 2, "|   |", "t")
        L.text(hx - 2, ground - 1, "|  .|", "t")
    sails(L, f, hx, hy, 9.5 if small else 17, 3.2 if small else 5)
    # the meadow: a breeze crosses the tufts twice a loop
    for x in range(W):
        L.put(x, ground, "_", "g")
        for k, y in enumerate(range(ground + 1, H)):
            if (x + k * 4) % 7 < 2:
                bend = wave(2 * f / FRAMES - x / 22 - k / 5)
                L.put(x, y, "/" if bend > .5 else "\\" if bend < -.5 else "|", "g")
    for i, x in enumerate([4, 28] if small else [7, 19, 52, 64]):
        L.put(x + (wave(2 * f / FRAMES - x / 18) > .45), ground - 1, "*", "ymry"[i])
    return L


register("windmill", "Windmill", "Turning sails over a meadow in the breeze.", windmill)


# ---------- orbiting planets ----------
def planets(W, H, f):
    """planets on tilted rings, behind the sun on the far side and in front of it on the near one"""
    L = Layer(W, H)
    small = W < 50
    cx, cy = (16, 5) if small else (35, 10)
    sun = (["  _", "/***\\", "\\***/", "  \u00af"] if small else
           ["   _____", " .'*****`.", "/*********\\", "\\*********/", " `._____.'"])
    sx, sy = cx - (2 if small else 5), cy - (1 if small else 2)
    # ring: (half width, half height, turns a loop, phases, far mark, near mark, role)
    orbits = ([(7, 1.4, 2, (.1,), ["o"], ["(o)"], "c"), (15, 4.6, .5, (.3, .8), ["o"], ["(O)"], "m")] if small else
              [(12, 2.1, 2, (.1,), ["o"], ["(o)"], "c"),
               (22, 5.5, 1, (.55,), ["()"], [" .--.", "(::::)", " `--'"], "r"),
               (33, 9.4, .5, (.2, .7), ["-o-"], ["--(O)--"], "m")])
    for rx, ry, *_ in orbits:
        last = None
        for i in range(720):
            a = i * math.pi / 360
            x, y = round(cx + rx * math.cos(a)), round(cy + ry * math.sin(a))
            if last is None or abs(x - last[0]) >= 2 or abs(y - last[1]) >= 2:
                L.put(x, y, "\u00b7", "d")
                last = x, y
    twinkle(L, f, 4, 8 if small else 18, H,
            lambda x, y: (x - cx) ** 2 / (W / 2 - 1) ** 2 + (y - cy) ** 2 / (H / 2) ** 2 > 1.05)

    def planet(rx, ry, turns, phase, far, near, role):
        a = 2 * math.pi * (turns * f / FRAMES + phase)
        mark = near if math.sin(a) > .25 else far
        x = round(cx + rx * math.cos(a) - (len(mark[-1]) - 1) / 2)
        y = round(cy + ry * math.sin(a)) - len(mark) // 2
        return math.sin(a) >= 0, x, y, mark, role

    def solid(x, y, rows, role):
        """nothing shows through between the first and last mark of a row"""
        for j, row in enumerate(rows):
            lead = len(row) - len(row.lstrip())
            L.clear(x + lead, y + j, x + len(row.rstrip()) - 1, y + j)
            L.text(x, y + j, row, role)

    bodies = [planet(rx, ry, turns, p, far, near, role)
              for rx, ry, turns, phases, far, near, role in orbits for p in phases]
    # the far side first, then the sun over it, then the near side over the sun
    for near_side in (False, True):
        for front, x, y, mark, role in bodies:
            if front == near_side:
                solid(x, y, mark, role)
        if not near_side:
            solid(sx, sy, sun, "y")
            # its rays shimmer, every other one in turn
            out = (f // 5) % 2
            rays = ([(-4, 0, "-"), (4, 0, "-")] if small else
                    [(-8, 0, "-"), (-6, -3, "\\"), (0, -3, "|"), (6, -3, "/"),
                     (8, 0, "-"), (6, 3, "\\"), (0, 3, "|"), (-6, 3, "/")])
            for i, (dx, dy, c) in enumerate(rays):
                L.put(cx + dx, cy + dy, c, "y" if i % 2 == out else "d")
    return L


register("orbiting-planets", "Orbiting planets", "Planets circle a sun, passing before and behind it.", planets)
