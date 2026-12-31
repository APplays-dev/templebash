"""five moving lettering pieces; fn(W, H, f), frame 0 is the best still"""
import math
from build import live
from lib import Layer
from art_common import *

MS = 150
WORD = "templebash"


# ---------- typewriter ----------
def typed(f):
    """(letters on the paper, cursor on, key lit) for frame f of 50: hold, rub out, wait, type"""
    if f < 16:
        return 10, f % 6 < 3, None
    if f < 26:
        return 25 - f, True, "<"
    if f < 30:
        return 0, (f - 26) < 2, None
    n = (f - 30) // 2 + 1
    return n, True, WORD[n - 1] if (f - 30) % 2 == 0 or n == 10 and f < 49 else None


def typewriter(W, H, f):
    L = Layer(W, H)
    n, cur, key = typed(f)
    if W < 50:
        L.box(0, 1, 33, 6, "round", "d")
        for i, c in enumerate(WORD[:n]):
            L.sprite(2 + 3 * i, 2, THIN[c], "t")
        if cur:
            L.put(min(2 + 3 * n, 32), 4, "▌", "a")
        L.text(0, 7, "╘" + "═" * 32 + "╛", "d")
        for j, row in enumerate(("q w e r t y u i o p", " a s d f g h j k l", "   z x c v b n m")):
            for i, c in enumerate(row):
                if c != " ":
                    L.put(7 + i, 8 + j, c, "a" if c == key else "d")
        L.text(9, 11, "└────────────┘", "f")
        if key == "<":
            L.text(28, 8, "bksp", "a")
        return L
    # the sheet
    L.hline(1, 70, 0, "─", "d")
    L.put(0, 0, "╭", "d"); L.put(71, 0, "╮", "d")
    L.vline(0, 1, 10, "│", "d"); L.vline(71, 1, 10, "│", "d")
    B = Bits(W, H)
    for i, c in enumerate(WORD[:n]):
        B.glyph(LOW[c], 13 + 12 * i, 5, "t")
    B.onto(L)
    if cur:
        x = 7 + 6 * n if n < 10 else 67
        L.vline(x, 4, 7, "▌", "a")
    # roller
    L.text(0, 11, "o╞" + "═" * 68 + "╡o", "d")
    for j, row in enumerate(("qwertyuiop", "asdfghjkl", "zxcvbnm")):
        for i, c in enumerate(row):
            x, y = 9 + 3 * j + 5 * i, 13 + 3 * j
            on = c == key
            r = "a" if on else "f"
            L.text(x, y, "╭─╮", r); L.text(x, y + 1, "│ │", r); L.text(x, y + 2, "╰─╯", r)
            L.put(x + 1, y + 1, c, "a" if on else "d")
    r = "a" if key == "<" else "f"
    L.text(59, 13, "╭────╮", r); L.text(59, 14, "│    │", r); L.text(59, 15, "╰────╯", r)
    L.text(60, 14, "bksp", "a" if key == "<" else "d")
    return L


# ---------- decode ----------
SIGNS = "#$%&*+=?@<>/\\|01{}[]^~:;"


def decode_state(f):
    """how many letters have settled, and how many have been scrambled again; 48 frames"""
    if f < 16:
        return 10, 0
    if f < 21:
        return 10, (f - 15) * 2
    return max(0, min(10, (f - 22) * 10 // 23 + 0)) if f < 46 else 10, 10


def decode(W, H, f):
    L = Layer(W, H)
    small = W < 50
    done, gone = decode_state(f)

    def open_(i):
        if f < 16:
            return False
        if f < 21:
            return i < gone
        return i >= done

    tick = f // 2
    # sparse signs behind, changing one at a time
    for y in range(H):
        for x in range(W):
            if lcg(x, y, 7) % (23 if small else 19) == 0:
                L.put(x, y, pick(SIGNS, x, y, (f + lcg(x, y) % 48) % 48 // 12), "f")
    if small:
        L.clear(1, 2, 32, 8)
        for i, c in enumerate(WORD):
            x = 2 + 3 * i
            if open_(i):
                for j, row in enumerate(THIN[c]):
                    for k, ch in enumerate(row):
                        if ch != " ":
                            L.put(x + k, 4 + j, pick(SIGNS, x + k, j, tick), "g" if lcg(x + k, j, tick) % 3 == 0 else "d")
            else:
                L.sprite(x, 4, THIN[c], "a" if f >= 46 or (f < 16 and i == f - 4) else "t")
    else:
        L.clear(0, 4, 71, 14)
        for i, c in enumerate(WORD.upper()):
            x0 = 2 + 7 * i
            unset = open_(i)
            for j, row in enumerate(CAPS[c]):
                for k, p in enumerate(row):
                    if p != "#":
                        continue
                    x, y = x0 + k, 6 + j
                    if unset:
                        L.put(x, y, pick(SIGNS, x, y, tick), "g" if lcg(x, y, tick) % 3 == 0 else "d")
                    else:
                        sheen = f < 16 and abs((x + y) - (f - 2) * 7) < 4
                        L.put(x, y, c, "a" if sheen else "t")
    n = sum(0 if open_(i) else 1 for i in range(10))
    bw = 20 if small else 40
    x, y = (W - bw - 8) // 2, 10 if small else 17
    L.clear(x - 1, y, x + bw + 8, y)
    L.put(x, y, "[", "d"); L.put(x + bw + 1, y, "]", "d")
    for k in range(bw):
        L.put(x + 1 + k, y, "=" if k < n * bw // 10 else "-", "a" if k < n * bw // 10 else "f")
    L.text(x + bw + 3, y, "%3d%%" % (n * 10), "a" if n == 10 else "d")
    if not small:
        msg = "> templebash is ready" if n == 10 else "> decoding the name.."
        L.clear(25, 19, 47, 19)
        L.text(25, 19, msg, "d", transparent="\0")
    return L


# ---------- neon sign ----------
TUBE = {
    "B": ["╭──────╮  ", "│ ╭──╮ ╰╮ ", "│ ╰──╯ ╭╯ ", "│ ╭──╮ ╰╮ ", "│ │  │  │ ", "│ ╰──╯ ╭╯ ", "╰──────╯  "],
    "A": ["  ╭────╮  ", " ╭╯╭──╮╰╮ ", " │ │  │ │ ", " │ ╰──╯ │ ", " │ ╭──╮ │ ", " │ │  │ │ ", " ╰─╯  ╰─╯ "],
    "S": [" ╭──────╮ ", "╭╯ ╭────╯ ", "│  ╰───╮  ", "╰────╮ ╰╮ ", "     │  │ ", "╭────╯ ╭╯ ", "╰──────╯  "],
    "H": ["╭─╮  ╭─╮  ", "│ │  │ │  ", "│ ╰──╯ │  ", "│ ╭──╮ │  ", "│ │  │ │  ", "│ │  │ │  ", "╰─╯  ╰─╯  "],
}


def lit(f, k, n=8):
    """is tube k of n lit at frame f of 48: all on, out one by one, back one by one with one flicker"""
    if f < 18:
        return True
    if f < 27:
        return k < n - (f - 17)
    t0 = 28 + 2 * k
    if f < t0:
        return False
    return not (f - t0 in (2, 3))


def glow(L, cells, role):
    for x, y in cells:
        for dx, dy in ((-1, 0), (1, 0), (0, -1), (0, 1)):
            X, Y = x + dx, y + dy
            if 0 <= X < L.W and 0 <= Y < L.H and not L.cover[Y, X]:
                L.put(X, Y, "·", role, opaque=False)


def tube(L, x, y, rows, role, on, halo=True):
    cells = []
    for j, row in enumerate(rows):
        for i, c in enumerate(row):
            if c != " ":
                L.put(x + i, y + j, c, role if on else "f")
                cells.append((x + i, y + j))
    return (cells, role) if on and halo else ([], role)


def neon(W, H, f):
    L = Layer(W, H)
    small = W < 50
    halos = []
    if small:
        frame_on = lit(f, 0, 7)
        L.box(2, 1, 31, 10, "round", "a" if frame_on else "f")
        L.put(8, 0, "│", "d"); L.put(25, 0, "│", "d")
        L.put(8, 1, "┴", "a" if frame_on else "f"); L.put(25, 1, "┴", "a" if frame_on else "f")
        L.text(11, 2, "t e m p l e", "y" if lit(f, 1, 7) else "f")
        for i, (c, r) in enumerate(zip("bash", "mycg")):
            halos.append(tube(L, 9 + 4 * i, 4, THIN[c], r, lit(f, 2 + i, 7), False))
        L.text(8, 8, "━" * 18, "r" if lit(f, 6, 7) else "f")
        if lit(f, 6, 7):
            L.text(1, 11, "· " * 16, "f")
        return L
    fr = lit(f, 0)
    L.box(6, 2, 65, 20, "double", "d")
    L.box(8, 3, 63, 19, "round", "r" if fr else "f")
    for x in (18, 53):
        L.put(x, 0, "○", "d"); L.put(x, 1, "│", "d"); L.put(x, 2, "╩", "d")
    halos.append(tube(L, 25, 5, ["── t e m p l e ──"[:0] or "━━  t e m p l e  ━━"], "y", lit(f, 1), False))
    for i, (c, r) in enumerate(zip("BASH", "mycg")):
        halos.append(tube(L, 15 + 11 * i, 8, TUBE[c], r, lit(f, 2 + i)))
    halos.append(tube(L, 15, 16, ["━" * 42], "r", lit(f, 6), False))
    halos.append(tube(L, 24, 17, ["o p e n   a l l   n i g h t"[:0] or "o p e n   a l l   d a y"], "c", lit(f, 7), False))
    for cells, role in halos:
        glow(L, cells, role)
    return L


# ---------- split-flap board ----------
WORDS = ("HELLO", "READY", "BUILD")
ALPHA = "ABCDEFGHIJKLMNOPQRSTUVWXYZ"


def flap(r, c, f):
    """(letter shown, letter it is turning into or None); 56 frames, frame 0 all settled"""
    target = WORDS[r][c]
    start = 20 + 6 * r + 2 * c
    k = f - start
    steps = 6
    if k < 0 or k >= 2 * steps:
        return target, None
    i = ALPHA.index(target)
    seq = [ALPHA[(i - (steps - s) * 3) % 26] for s in range(1, steps)]
    seq = [target] + seq + [target]
    s = k // 2
    return (seq[s], seq[s + 1]) if k % 2 == 0 else (seq[s + 1], None)


def splitflap(W, H, f):
    L = Layer(W, H)
    small = W < 50
    roles = "tya"
    if small:
        for r in range(3):
            for c in range(5):
                x, y = 2 + 6 * c, 1 + 3 * r + r // 3
                a, b = flap(r, c, f)
                L.box(x, y, x + 4, y + 2, "light", "f")
                L.put(x, y + 1, "┤", "f"); L.put(x + 4, y + 1, "├", "f")
                if b:
                    L.put(x + 1, y + 1, "─", "d"); L.put(x + 2, y + 1, b, "d"); L.put(x + 3, y + 1, "─", "d")
                else:
                    L.put(x + 2, y + 1, a, roles[r])
        return L
    L.box(9, 0, 62, 21, "double", "d")
    B = Bits(W, H)
    for r in range(3):
        for c in range(5):
            x, y = 12 + 10 * c, 1 + 7 * r - (r == 1) * 0 - (r == 2) * 1
            y = (1, 8, 15)[r]
            a, b = flap(r, c, f)
            L.box(x, y, x + 7, y + 5, "round", "f")
            L.put(x, y + 3, "┤", "d"); L.put(x + 7, y + 3, "├", "d")
            top = 2 * y + 2
            if b:
                rows = CAPS[b][:3] + [".....", ".....", ] + CAPS[a][5:]
                B.glyph(rows, 2 * x + 3, top, "d")
                L.hline(x + 1, x + 6, y + 3, "─", "d")
            else:
                B.glyph(CAPS[a], 2 * x + 3, top, roles[r])
    B.onto(L)
    for y in (4, 11, 18):
        L.put(5, y, "▸", "d"); L.put(66, y, "◂", "d")
    return L


# ---------- wave word ----------
def band(x, f, period):
    """the colour that runs through the word: one bright band per period, crossing once a loop"""
    p = (x - f * period // 40) % period
    return "c" if p < period // 6 else "b" if p < period // 3 else "m" if p < period // 2 else "t"


def wavew(W, H, f):
    L = Layer(W, H)
    small = W < 50
    text = "make waves"
    if small:
        x = 2
        i = 0
        for c in text:
            if c == " ":
                x += 2
                continue
            dy = round(1.4 * math.sin(2 * math.pi * (f / 40 - i / 9)))
            for j, row in enumerate(THIN[c]):
                for k, ch in enumerate(row):
                    if ch != " ":
                        L.put(x + k, 3 + dy + j, ch, band(x + k, f, 36))
            x += 3
            i += 1
        for x in range(W):
            h = math.sin(2 * math.pi * (f / 40 - (x - 2) / 29))
            L.put(x, 9 - (h > .5), "~" if h > -.3 else "-", "c")
            if (x + f // 4) % 5 < 2:
                L.put(x, 11, "~", "b")
        return L
    B = Bits(W, H)
    xs, x = [], 6
    for c in text:
        if c == " ":
            x += 8
            continue
        xs.append((c, x))
        x += 14
    for i, (c, x) in enumerate(xs):
        dy = round(4 * math.sin(2 * math.pi * (f / 40 - i / 9)))
        B.glyph(LOW[c], x + 1, 7 + dy, lambda sx, sy: band(sx // 2, f, 72))
    B.onto(L)
    for x in range(W):
        h = math.sin(2 * math.pi * (f / 40 - (x - 4) / 63))
        y = 16.5 - 1.2 * h
        row = int(math.floor(y))
        L.put(x, row, "¯" if y - row < .34 else "-" if y - row < .67 else "_", "c")
        for k, (yy, per, sp) in enumerate(((19, 10, 1), (21, 8, -1))):
            p = (x + sp * f // (4 if per == 10 else 5) + 3 * k) % per
            if p < 3:
                L.put(x, yy + (h > .3) * (-1), "~" if p == 1 else "-", "b")
    return L


ALL = [
    ("typewriter", "Typewriter", typewriter, 50, "block-shading", "templebash typed key by key on a typewriter."),
    ("decode", "Decode", decode, 48, "ascii-shading", "Random signs settle into the name."),
    ("neon-sign", "Neon sign", neon, 48, "line-drawing", "Tubes light one by one, then glow."),
    ("split-flap", "Split-flap board", splitflap, 56, "block-shading", "Rows of flaps turn to HELLO, READY, BUILD."),
    ("wave-word", "Wave word", wavew, 40, "block-shading", "Letters ride a slow wave."),
]
for pid, name, fn, n, tech, note in ALL:
    for size in ("large", "small"):
        t = "line-drawing" if size == "small" and tech == "block-shading" else tech
        live(f"{pid}-{size}", name, "neutral", size, t, frames=n, ms=MS, note=note, bg="any", packed=True,
             fallback=f"{pid}-small" if size == "large" else None)(fn)
