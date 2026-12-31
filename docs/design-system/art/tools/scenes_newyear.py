"""Fireworks and a New Year drone show over homes and a park, in three sizes each.
The New Year piece reads MAKE. BREAK. SHIP. in letters, and drones write 2027 under it.
Everything is a function of the frame number modulo the length of the loop, so it has no seam, and
the first frame is the still that shows when motion is off."""
import math
import random

from build import live
from gridkit import G

FRAMES = 64  # fireworks
SHOW = 80  # new year: the year is held, the drones land and fly up again
MS = 125
RISE = 10  # frames a rocket climbs before it bursts
TAU = 2 * math.pi


def noise(*k):
    n = 2166136261
    for v in k:
        n = ((n ^ int(v)) * 16777619) & 0xFFFFFFFF
    return n >> 7


def clock(f, start, loop=FRAMES):
    """frames since the burst that starts at `start`; negative while its rocket climbs"""
    return (f - start + RISE) % loop - RISE


def stroke(dx, dy):
    """the line character that runs along a movement of dx columns and dy rows"""
    dy *= 2  # a row is as tall as two columns
    if abs(dx) > 2.2 * abs(dy):
        return "-"
    if abs(dy) > 2.2 * abs(dx):
        return "|"
    return "\\" if dx * dy > 0 else "/"


def rocket(g, t, x, y, ground):
    p = (t + RISE) / RISE
    at = ground + (y - ground) * (1 - (1 - p) ** 2)
    for i, (ch, role) in enumerate((("|", "y"), (":", "y"), (".", "d"), (".", "f"))):
        row = round(at) + i
        if row < ground:
            g.under(x, row, ch, role)


def burst(g, t, x, y, r, kind, role):
    """`r` is the radius in rows"""
    life = 30 if kind == "willow" else 22
    if not 0 <= t < life:
        return
    willow, ring = kind == "willow", kind == "ring"
    n = round({"round": 9 + 1.3 * r, "ring": 10 + 2.6 * r, "willow": 8 + r}[kind])
    fall = 0.020 if willow else 0.006
    speed = 6.0 if willow else 4.0

    def at(a, t, reach=1.0):
        rr = r * reach * (1 - math.exp(-t / speed))
        return x + 2 * rr * math.cos(a), y + rr * math.sin(a) + fall * t * t

    if t < 3:
        g.put(x, y, "*", "t")
        if t:
            g.put(x - 1, y, "+", role)
            g.put(x + 1, y, "+", role)
    shells = [(n, 1.0, 0.0)]
    if kind == "round":
        shells.append((n // 2, 0.5, 0.45))
    fade = life - 8
    for shell, (count, reach, turn) in enumerate(shells):
        for i in range(count):
            # sparks go out one by one, not all at once
            if t > fade and noise(i, shell, x) % 8 < t - fade:
                continue
            a = TAU * (i + turn) / count - math.pi / 2
            tail = 7 if willow else 0 if ring else 2
            for back in range(tail, 0, -1):
                t0 = t - back * (1 if willow else 2)
                if t0 < 1 or (not willow and t > 11):
                    continue
                px, py = at(a, t0, reach)
                nx, ny = at(a, t0 + 1, reach)
                tone = role if back <= 2 else "d" if back <= 5 else "f"
                g.put(round(px), round(py), stroke(nx - px, ny - py) if back <= 4 else ".", tone)
            px, py = at(a, t, reach)
            if ring:
                ch = "o" if t < 8 else "°" if t < 13 else "·" if t < 18 else "."
            else:
                ch = "*" if t < 7 else "+" if t < 12 else "·" if t < 18 else "."
            g.put(round(px), round(py), ch, role if t < 18 else "d")


def stars(g, f, rows, every, seed):
    rnd = random.Random(seed)
    for i in range(g.w * rows // every):
        x, y = rnd.randrange(g.w), rnd.randrange(rows)
        lit = i % 5 == 0 and (f + 7 * i) % 16 < 3
        g.under(x, y, "+" if lit else ".", "d" if lit else "f")


# ---------- the city: homes and a park ----------
# rows, and how many of the first rows are roof
HOMES = {
    "wide": (("    /\\    ", "  /    \\  ", "/________\\", "│ ▪    ▪ │", "│ ▪ ┌┐ ▪ │", "┴───┴┴───┴"), 3),
    "low": (("   /\\   ", " /    \\ ", "/______\\", "│ ▪  ▪ │", "┴──────┴"), 3),
    "tall": (("  /\\  ", " /  \\ ", "/____\\", "│▪  ▪│", "│    │", "│▪ ▯▪│", "┴────┴"), 3),
    "tiny": (("  /\\  ", " /__\\ ", " │▪▪│ ", "─┴──┴─"), 2),
}
TREE = (" .&&. ", "&&&&&&", " `&&' ", "  ││  ")
PINE = ("  ^  ", " /^\\ ", " /^\\ ", "//^\\\\", "  │  ")
LAMP = (" ¤ ", " │ ", " │ ", " │ ", "─┴─")
BENCH = ("╞══╡", "╵  ╵")
PERSON = (" o ", "/│\\", "/ \\")
CHEER = ("\\o/", " │ ", "/ \\")
FOUNTAIN = ((" .  :  . ", "  ' : '  ", "╲___┴___╱", " ╰─────╯ "),
            ("  . : .  ", " '  :  ' ", "╲___┴___╱", " ╰─────╯ "))

# what stands where, by size; the bunting hangs between the two lamps
TOWNS = {
    "full": ([("wide", 0, "r"), ("tall", 10, "m"), ("low", 17, "g"), ("tree", 26), ("lamp", 33),
              ("person", 38, "t"), ("cheer", 42, "a"), ("fountain", 46), ("person", 57, "m"),
              ("bench", 60), ("lamp", 65), ("pine", 69), ("low", 75, "r"), ("tall", 84, "g"),
              ("wide", 90, "m")], (35, 65)),
    "large": ([("wide", 0, "r"), ("low", 10, "m"), ("tree", 19), ("lamp", 26), ("person", 30, "t"),
               ("fountain", 34), ("cheer", 44, "a"), ("lamp", 48), ("low", 52, "g"),
               ("wide", 62, "r")], (28, 49)),
    "small": ([("tiny", 6 * i, role) for i, role in enumerate("rmgrmg")], None),
}


def stand(g, rows, x, base):
    """the top row of a thing that stands on row `base`; what is behind it is hidden"""
    top = base - len(rows) + 1
    for j, row in enumerate(rows):
        if row.strip():
            lead = len(row) - len(row.lstrip())
            g.clear(x + lead, top + j, len(row.strip()))
    return top


def town(g, f, size, base, loop):
    things, bunting = TOWNS[size]
    for kind, x, *role in things:
        if kind in HOMES:
            rows, roof = HOMES[kind]
            top = stand(g, rows, x, base)
            for j, row in enumerate(rows):
                for i, ch in enumerate(row):
                    if ch == "▪":
                        # a few windows go dark for a while
                        off = noise(x, i, j) % 6 == 0 and (f + noise(i, j)) % loop < loop // 3
                        g.put(x + i, top + j, "▫" if off else "▪", "f" if off else "y")
                    elif ch == "▯":
                        g.put(x + i, top + j, "▪", "y")
                    else:
                        g.put(x + i, top + j, ch, role[0] if j < roof else "d")
            continue
        rows = {"tree": TREE, "pine": PINE, "lamp": LAMP, "bench": BENCH, "person": PERSON,
                "cheer": CHEER if f % 16 < 8 else PERSON, "fountain": FOUNTAIN[f % 8 // 4]}[kind]
        top = stand(g, rows, x, base)
        for j, row in enumerate(rows):
            for i, ch in enumerate(row):
                if kind in ("tree", "pine"):
                    tone = "d" if ch == "│" else "g"
                elif kind == "lamp":
                    tone = "y" if ch == "¤" else "d"
                elif kind == "fountain":
                    tone = "t" if j < 2 else "d"
                else:
                    tone = role[0] if role else "d"
                g.put(x + i, top + j, ch, tone)
    if bunting:
        x0, x1 = bunting
        row = base - len(LAMP) + 1
        for x in range(x0 + 1, x1):
            if (x - x0) % 3:
                g.under(x, row, "─", "f")
            else:
                g.put(x, row, "▼", "rygm"[(x - x0) // 3 % 4])


# ---------- fireworks ----------
# columns, rows, row the town stands on, bursts (start, x, y, radius, kind, role), heart of drones
SHOWS = {
    "full": (100, 26, 19, [
        (50, 71, 5, 7.0, "willow", "y"), (58, 14, 8, 6.0, "round", "r"), (60, 88, 6, 5.5, "ring", "m"),
        (12, 76, 8, 6.0, "round", "g"), (22, 27, 6, 5.0, "ring", "y"),
        (32, 79, 5, 6.5, "willow", "y"), (41, 22, 8, 5.5, "round", "m")], (44, 3)),
    "large": (72, 20, 14, [
        (50, 51, 4, 5.0, "willow", "y"), (58, 10, 6, 4.5, "round", "r"), (60, 62, 5, 4.0, "ring", "m"),
        (12, 53, 6, 4.5, "round", "g"), (22, 16, 4, 3.5, "ring", "y"),
        (32, 58, 4, 4.5, "willow", "y"), (41, 13, 6, 4.0, "round", "m")], (30, 2)),
    "small": (36, 12, 9, [
        (52, 9, 2, 2.6, "willow", "y"), (58, 6, 3, 2.6, "round", "r"), (60, 29, 3, 2.4, "ring", "m"),
        (16, 27, 3, 2.6, "round", "g"), (34, 8, 2, 2.4, "ring", "y")], (14, 2)),
}
HEART = (" ## ## ", "#  #  #", "#     #", " #   # ", "  # #  ", "   #   ")
VEE = ("#   #", " # # ", "  #  ")


def heart(g, f, size, x, y):
    """drones that hold a heart over the town (a small wedge where there is no room for one)"""
    shape = VEE if size == "small" else HEART
    dots = [(x + 2 * i, y + j) for j, row in enumerate(shape) for i, ch in enumerate(row) if ch == "#"]
    for i, (px, py) in enumerate(dots):
        g.clear(px - 1, py, 3)
    for i, (px, py) in enumerate(dots):
        g.put(px, py, "●", "t" if (i * 5 - f) % 16 < 3 else "a")


def water(g, f, shore):
    top = shore + 2
    deep = g.h - top
    if deep <= 0:
        return
    sky = max(shore - 7, 1)
    for y in range(sky if shore > 9 else 0):
        for x in range(g.w):
            role = g.r[y][x]
            if role in "rgymt" and noise(x, y) % 3:
                row = top + min((sky - 1 - y) * deep // sky, deep - 1)
                sway = round(math.sin(TAU * f / 16 + row * 1.9))
                g.under(x + sway, row, "~" if (x + row) % 3 else "-", role if (x + y) % 2 else "d")
    for row in range(deep):
        step = 13 + 4 * (row % 3)
        # one whole step in a loop, so the ripples meet themselves
        drift = (f * step // FRAMES) * (1 if row % 2 else -1)
        for x in range(g.w):
            if (x + drift + 5 * row) % step < 2 + row % 2:
                g.under(x, top + row, "~", "f")


def show(size):
    w, h, shore, bursts, love = SHOWS[size]

    def draw(f):
        g = G(w, h)
        for start, x, y, r, kind, role in bursts:
            t = clock(f, start)
            if t < 0:
                rocket(g, t, x, y, shore)
            else:
                burst(g, t, x, y, r, kind, role)
        stars(g, f, shore - 7, 70, 4)
        heart(g, f, size, *love)
        town(g, f, size, shore, FRAMES)
        g.put(0, shore + 1, "─" * g.w, "f")
        water(g, f, shore)
        return g

    return lambda W, H, f: draw(f).layer()


# ---------- new year ----------
# the words, five rows high; B and R are shaped so that neither reads as 8
BIG = {
    "M": ("╔╗  ╔╗", "║╚╗╔╝║", "║ ╚╝ ║", "║    ║", "║    ║"),
    "A": ("╔═══╗", "║   ║", "╠═══╣", "║   ║", "║   ║"),
    "K": ("║  ╔╝", "║ ╔╝ ", "╠═╣  ", "║ ╚╗ ", "║  ╚╗"),
    "E": ("╔════", "║    ", "╠═══ ", "║    ", "╚════"),
    ".": (" ", " ", " ", " ", "▪"),
    "B": ("╔═══╗ ", "║   ║ ", "╠═══╩╗", "║    ║", "╚════╝"),
    "R": ("╔═══╗", "║   ║", "╠══╦╝", "║  ╚╗", "║   ║"),
    "S": ("╔════", "║    ", "╚═══╗", "    ║", "════╝"),
    "H": ("║   ║", "║   ║", "╠═══╣", "║   ║", "║   ║"),
    "I": ("═╦═", " ║ ", " ║ ", " ║ ", "═╩═"),
    "P": ("╔═══╗", "║   ║", "╠═══╝", "║    ", "║    "),
}
# the words of the large size, three rows high in single lines
LITTLE = {
    "M": ("┌╮╭┐", "│╰╯│", "╵  ╵"),
    "A": ("┌─┐", "├─┤", "╵ ╵"),
    "K": ("╷╭╴", "├┤ ", "╵╰╴"),
    "E": ("┌─╴", "├─ ", "└─╴"),
    ".": (" ", " ", "▪"),
    "B": ("┌─╮", "├─┤", "└─╯"),
    "R": ("┌─╮", "├┬╯", "╵╰╴"),
    "S": ("╭─╴", "╰─╮", "╶─╯"),
    "H": ("╷ ╷", "├─┤", "╵ ╵"),
    "I": ("╶┬╴", " │ ", "╶┴╴"),
    "P": ("┌─╮", "├─╯", "╵  "),
}
MOTTO = ("MAKE.", "BREAK.", "SHIP.")


def motto(font, space):
    """the line of words as rows of text"""
    if font is None:  # the small size: plain spaced capitals
        return ["  ".join(" ".join(word[:-1]) + "." for word in MOTTO)]
    rows = [""] * len(font["M"])
    for i, word in enumerate(MOTTO):
        for j, ch in enumerate(word):
            lead = " " * space if i and not j else " " if j else ""
            rows = [row + lead + part for row, part in zip(rows, font[ch])]
    return rows


# the year in points of light: a dot every other column, so the grid is square
DOTS7 = {
    "2": (" ### ", "#   #", "    #", "   # ", "  #  ", " #   ", "#####"),
    "0": (" ### ", "#   #", "#   #", "#   #", "#   #", "#   #", " ### "),
    "7": ("#####", "    #", "   # ", "   # ", "  #  ", "  #  ", "  #  "),
}
DOTS5 = {
    "2": ("###", "  #", "###", "#  ", "###"),
    "0": ("###", "# #", "# #", "# #", "###"),
    "7": ("###", "  #", "  #", "  #", "  #"),
}


def formation(dots, width, top, gap):
    wide = 2 * len(dots["2"][0]) - 1
    left = (width - 4 * wide - 3 * gap) // 2
    return [(left + k * (wide + gap) + 2 * i, top + j)
            for k, digit in enumerate("2027")
            for j, row in enumerate(dots[digit])
            for i, ch in enumerate(row) if ch == "#"]


def ease(p):
    return p * p * (3 - 2 * p)


def bend(a, b, c, p):
    return tuple(round((1 - p) ** 2 * u + 2 * p * (1 - p) * v + p * p * w) for u, v, w in zip(a, b, c))


def flight(f, i, target, pad, middle):
    """where drone `i` is in frame `f`, and whether it is in formation, flying or landed.
    It holds its place, drifts apart and down to the park, waits, and flies up again."""
    late = noise(i, 1) % 7
    tx, ty = target
    out = (tx + round((tx - middle) * .35) + noise(i, 2) % 9 - 4, ty + 1 + noise(i, 3) % 3)
    if f < 40 + late:
        return target, "formed"
    if f < 54 + late:
        return bend(target, out, pad, ease((f - 40 - late) / 14)), "flying"
    if f < 60 + late:
        return pad, "landed"
    p = min((f - 60 - late) / 13, 1)
    if p == 1:
        return target, "formed"
    return bend(pad, (tx, (ty + pad[1]) // 2 + 2), target, ease(p)), "flying"


# columns, rows, font, gap between words, row of the words, year (dots, top, gap), row of the drone
# pads, width of the pads, row the town stands on, bursts
CARDS = {
    "full": (100, 26, BIG, 3, 1, (DOTS7, 7, 4), 24, (30, 70), 23, [
        (74, 11, 10, 3.6, "round", "r"), (70, 88, 10, 3.6, "ring", "m"), (14, 18, 11, 3.2, "ring", "g"),
        (30, 85, 10, 3.6, "round", "y"), (50, 10, 10, 3.4, "willow", "y")]),
    "large": (72, 20, LITTLE, 3, 1, (DOTS7, 5, 4), 18, (18, 54), 17, [
        (74, 5, 7, 2.4, "round", "r"), (70, 66, 7, 2.4, "ring", "m"), (20, 6, 9, 2.0, "ring", "g"),
        (44, 65, 8, 2.4, "round", "y")]),
    "small": (36, 12, None, 0, 1, (DOTS5, 3, 3), 11, (6, 30), 11, []),
}


def card(size):
    w, h, font, space, line_at, (dots, top, gap), pad_row, (p0, p1), base, bursts = CARDS[size]
    words = motto(font, space)
    spots = formation(dots, w, top, gap)
    # pads in the order of the places, so that paths cross little
    order = sorted(range(len(spots)), key=lambda i: spots[i])
    pads = {i: (p0 + rank * (p1 - p0) // max(len(spots) - 1, 1), pad_row) for rank, i in enumerate(order)}

    def draw(f):
        g = G(w, h)
        for start, x, y, r, kind, role in bursts:
            t = clock(f, start, SHOW)
            if t >= 0:
                burst(g, t, x, y, r, kind, role)
            else:
                rocket(g, t, x, y, base)
        stars(g, f, top + len(dots["2"]), 60, 9)
        # no star may stand among the points of the year
        for y in range(top, top + len(dots["2"])):
            g.clear(spots[0][0] - 1, y, max(x for x, _ in spots) - spots[0][0] + 3)
        # a band of light crosses the words and the year once in a loop; the still has none
        band = f * (w + 90) / SHOW - 30
        lit = lambda x, y: abs(x + 2 * y - band) < 4
        for i, spot in enumerate(spots):
            (x, y), state = flight(f, i, spot, pads[i], w // 2)
            if state == "formed":
                g.clear(x - 1, y, 3)
                g.put(x, y, "●", "t" if lit(x, y) else "a")
            elif state == "flying":
                (bx, by), _ = flight((f - 1) % SHOW, i, spot, pads[i], w // 2)
                if (bx, by) != (x, y):
                    g.under(bx, by, "·", "d")
                g.put(x, y, "•", "a")
        town(g, f, size, base, SHOW)
        if base + 1 < h:
            g.put(0, base + 1, "─" * w, "f")
        if base + 2 < h:
            for x in range(w):
                if noise(x, 7) % 5 == 0:
                    g.put(x, base + 2, "\"'," [noise(x, 8) % 3], "g")
        # landed drones glow on the ground
        for i, spot in enumerate(spots):
            (x, y), state = flight(f, i, spot, pads[i], w // 2)
            if state == "landed":
                g.put(x, y, "•", "a")
        # the words are drawn last and nothing comes near them
        left = (w - len(words[0])) // 2
        for y in range(line_at - (size != "small"), line_at + len(words) + 1):
            g.clear(left - 2, y, len(words[0]) + 4)
        for j, row in enumerate(words):
            for i, ch in enumerate(row):
                g.put(left + i, line_at + j, ch, "y" if lit(left + i, line_at + j) else "t")
        return g

    return lambda W, H, f: draw(f).layer()


NOTES = {"Fireworks": "Rockets burst over homes and a park, with a heart of drones.",
         "New Year": "Drones write 2027 over a city that celebrates."}


def register(pid, name, size, draw, fallback):
    w, h = SHOWS[size][:2] if name == "Fireworks" else CARDS[size][:2]
    live(pid, name, "neutral", size, "line-drawing", FRAMES if name == "Fireworks" else SHOW, MS,
         packed=True, fallback=fallback, bg="any", dims=(w, h), note=NOTES[name])(draw)


register("fireworks", "Fireworks", "full", show("full"), "fireworks-large")
register("fireworks-large", "Fireworks", "large", show("large"), "fireworks-small")
register("fireworks-small", "Fireworks", "small", show("small"), None)
register("new-year", "New Year", "full", card("full"), "new-year-large")
register("new-year-large", "New Year", "large", card("large"), "new-year-small")
register("new-year-small", "New Year", "small", card("small"), None)
