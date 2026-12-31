"""A pickup drives across the Mars base at night: a thin braille outline, 2 x 4 dots to a cell, facing right,
with a headlight beam and dust. It passes over the frames of the base picture, which repeat every FRAMES_BASE.
Straight edges only. Roof: one line falls 1 dot in 6 to a high cut-off tail, one falls 1 in 2 to a short nose."""
import math
import numpy as np
from build import live
from lib import Layer
from scenes_live import FRAMES as FRAMES_BASE, MS
from scenes_mars import mars_base

FRAMES = 120
BITS = [[0x01, 0x08], [0x02, 0x10], [0x04, 0x20], [0x40, 0x80]]
# W, H in cells; everything else in dots
SIX = dict(W=31, H=6, peak=36, belt=11, sill=18, nose=60, arch=12, axles=(13, 45), ay=19.0, r=5.0,
           glass=11, rear_glass=14, lamp_y=12)
SEVEN = dict(W=32, H=7, peak=36, belt=13, sill=21, nose=62, arch=15, axles=(13, 46), ay=22.0, r=5.4,
             glass=10, rear_glass=17, lamp_y=17)


def seg(m, x0, y0, x1, y1):
    n = max(abs(x1 - x0), abs(y1 - y0), 1)
    for i in range(n + 1):
        m[int(y0 + (y1 - y0) * i / n + .5), int(x0 + (x1 - x0) * i / n + .5)] = True


def sprite(phase, G=SEVEN):
    """W x H cells of (char, role); None lets the background through"""
    W, H, peak, belt, sill, nose, arch = (G[k] for k in ("W", "H", "peak", "belt", "sill", "nose", "arch"))
    axles, ay, R, glass, lamp_y = G["axles"], G["ay"], G["r"], G["glass"], G["lamp_y"]
    DW, DH = W * 2, H * 4
    tail = (peak - 1) // 6 + 1                       # height of the tail's top corner

    def roof(x):
        return tail - x // 6 if x < peak else (x - peak) // 2

    z = lambda: np.zeros((DH, DW), bool)
    line, lamp, red, trim, tyre, hub = z(), z(), z(), z(), z(), z()
    for x in range(nose + 1):
        line[roof(x), x] = True
    seg(line, 0, tail, 0, sill)
    seg(line, nose + 1, roof(nose) + 1, nose + 1, sill)
    seg(line, 0, belt, nose, belt)
    ends = [0]
    for cx in axles:                                 # trapezoid arches, 45 degree sides
        rise = sill - arch
        top = 11 - rise
        seg(trim, cx - 11, sill, cx - top, arch); seg(trim, cx - top, arch, cx + top, arch); seg(trim, cx + top, arch, cx + 11, sill)
        ends += [cx - 11, cx + 11]
    ends.append(nose + 1)
    for a, b in zip(ends[::2], ends[1::2]):
        if b > a:
            seg(line, a, sill, b, sill)
    # glass: one long wedge under the peak, edges parallel to the roof, one pillar
    rear = G["rear_glass"]
    corner = rear + 6
    for x in range(corner, peak + 1):
        line[roof(x) + 3, x] = True
    for x in range(peak, peak + 2 * (glass - 3) + 1):
        line[(x - peak) // 2 + 3, x] = True
    seg(line, rear, glass, corner, roof(corner) + 3)
    seg(line, rear, glass, peak + 2 * (glass - 3), glass)
    seg(line, peak - 1, 4, peak - 1, glass)
    seg(red, 0, tail + 1, 0, belt - 1)
    seg(lamp, nose - 4, lamp_y, nose + 1, lamp_y)
    for cx in axles:
        for y in range(DH):
            for x in range(DW):
                if R - 2 <= math.hypot(x - cx, y + .5 - ay) <= R:
                    tyre[y, x] = True
        for k in range(4):                           # four spokes, a quarter turn every four frames
            a = (phase / 4 + k) * math.pi / 2 + .2
            seg(hub, cx, int(ay), int(cx + 2.4 * math.cos(a) + .5), int(ay + 2.4 * math.sin(a)))
    out = [[None] * W for _ in range(H)]
    for cy in range(H):
        for cx in range(W):
            n = dict(lamp=0, red=0, line=0, trim=0, tyre=0, hub=0)
            bits = 0
            for dy in range(4):
                for dx in range(2):
                    y, x = cy * 4 + dy, cx * 2 + dx
                    for name, m in (("lamp", lamp), ("red", red), ("hub", hub), ("tyre", tyre), ("line", line), ("trim", trim)):
                        if m[y, x]:
                            bits |= BITS[dy][dx]; n[name] += 1
                            break
            # body cells are opaque: anything with a dot inside the outline
            inside = any(x <= nose + 1 and roof(min(x, nose)) <= y <= sill
                         for x in (cx * 2, cx * 2 + 1) for y in range(cy * 4, cy * 4 + 4))
            if bits:
                role = ("y" if n["lamp"] else "r" if n["red"] else
                        "t" if n["line"] >= max(1, n["trim"], n["tyre"] + 1) or n["hub"] > n["tyre"] else "d")
                out[cy][cx] = (chr(0x2800 + bits), role)
            elif inside:
                out[cy][cx] = (" ", ".")
    return out


SPRITES = {}


def sprites(geo):
    key = geo["W"]
    if key not in SPRITES:
        SPRITES[key] = [sprite(p, geo) for p in range(4)]
    return SPRITES[key]


BASES = {}


def base_frame(W, H, f):
    """the Mars base on its own, frame f of its loop, as grids of [char, role]"""
    if (W, H, f % FRAMES_BASE) not in BASES:
        lines, roles = mars_base(W, H, f % FRAMES_BASE).lines()
        BASES[(W, H, f % FRAMES_BASE)] = (lines, roles)
    return BASES[(W, H, f % FRAMES_BASE)]


def pickup(W, H, f, geo, start):
    """frame f: the pickup stands between the domes at frame 0, then drives off to the right, comes in again
    from the left, and is back where it began after FRAMES frames. `start` is its column at frame 0."""
    TW, TH = geo["W"], geo["H"]
    top = H - TH                  # the wheels stand on the bottom row
    first = -(TW + 6)             # fully outside
    travel = W - first            # one column a frame, then a pause until the loop ends
    assert travel <= FRAMES - 10, travel
    ground = int(H * .84) + 1     # the line of the ground: the roof clears the air round the truck, not this

    def truck_x(f):
        t = (f + start - first) % FRAMES
        return first + t if t < travel else None

    lines, roles = base_frame(W, H, f)
    g = [[[c, r] for c, r in zip(l, k)] for l, k in zip(lines, roles)]

    def put(x, y, ch, role):
        if 0 <= x < W and 0 <= y < H:
            g[y][x] = [ch, role if ch != " " else "."]

    # dust: puffs stay where the rear wheel left them, rise a little and thin out
    for age in range(11, 0, -1):
        born = (f - age) % FRAMES
        x0 = truck_x(born)
        if x0 is None:
            continue
        for k in range(2):
            h = (born * 7 + k * 5) % 11
            x = x0 + 1 - k * 2 - h % 2
            y = H - 1 - (1 if age > 2 and h % 3 else 0)     # stays under the ground line
            ch, role = ((":", "d") if age < 3 else ("°", "d") if age < 5 and h % 3 == 0 else
                        ("·", "d") if age < 7 else (".", "f"))
            if age > 8 and h % 2:
                continue
            put(x, y, ch, role)

    x0 = truck_x(f)
    if x0 is not None:
        cells = {(x0 + i, top + j): c for j, row in enumerate(sprites(geo)[x0 % 4]) for i, c in enumerate(row) if c}
        # one clear cell around the roof and the ends keeps the domes from running into the steel
        for (x, y) in cells:
            for dx, dy in ((-1, 0), (1, 0), (0, -1), (-1, -1), (1, -1)):
                if (x + dx, y + dy) not in cells and y + dy < H - 1 and y + dy != ground:
                    put(x + dx, y + dy, " ", ".")
        # headlight beam: a bright core at the light bar, widening and fading toward the ground
        nose = x0 + TW
        for dx, dy, ch, role in [(0, 2, "━", "y"), (1, 2, "━", "y"), (2, 2, "─", "y"), (3, 2, "─", "y"), (4, 2, "-", "y"),
                                 (5, 2, "-", "y"), (6, 2, "·", "y"), (7, 2, "·", "y"), (2, 3, "·", "y"), (4, 3, "-", "y"),
                                 (5, 3, "·", "y"), (6, 3, "-", "d"), (8, 3, "·", "d"), (6, 4, "·", "d"), (9, 4, "·", "d")]:
            put(nose + dx, top + dy + 2, ch, role)   # level with the light bar
        for (x, y), (ch, role) in cells.items():
            put(x, y, ch, role)
    out = Layer(W, H)
    out.ch = np.array([[c for c, _ in row] for row in g], dtype="<U1")
    out.role = np.array([[r for _, r in row] for row in g], dtype="<U1")
    return out


NOTE = "A pickup drives across a base on Mars at night, headlights on and dust behind it."
live("mars-base-truck", "Mars base and pickup", "mars", "large", "braille", frames=FRAMES, ms=MS, packed=True, note=NOTE,
     techniques=["braille", "line-drawing"], fallback="mars-base-truck-large", bg="dark")(
    lambda W, H, f: pickup(W, H, f, SEVEN, 18))
live("mars-base-truck-large", "Mars base and pickup", "mars", "large", "braille", frames=FRAMES, ms=MS, packed=True, note=NOTE,
     techniques=["braille", "line-drawing"], fallback="mars-planet", bg="dark", dims=(64, 20))(
    lambda W, H, f: pickup(W, H, f, SIX, 16))
