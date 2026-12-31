"""Rocket lift-off in three sizes, and the NIGHT SHIFT masthead."""
import math, random
from build import live, piece
from gridkit import G, FRAMES, moving, wave
from lib import Layer



def puffs(g, f, clouds):
    """billowing smoke: ring outlines with a light stipple, each puff breathing on its own"""
    discs = []
    for i, (x, y, r) in enumerate(clouds):
        k = 1 + .14 * wave(f, 1 + i % 2, i * 1.7)
        discs.append((2 * x + 2.2 * wave(f, 1, i * 2.3), 4 * y, r * k))
    edge, fill = [], []
    for y in range(4 * g.h):
        for x in range(2 * g.w):
            d = min(math.hypot((x - cx) * .8, y - cy) / r for cx, cy, r in discs)
            if d < 1:
                r = max(r for _, _, r in discs)
                (edge if d > 1 - 1.35 / r else fill).append((x, y))
    g.braille([(x, y) for x, y in fill if ((x * 73856093) ^ (y * 19349663)) % 17 == 0], 'd')
    g.braille(edge, 't')


def flames(g, f, cx, y, hw, rows):
    rnd = random.Random(f % 8)
    for i in range(rows):
        half = max(0, round(hw - 1 - i * (hw - 1) / rows))
        for x in range(cx - half, cx + half + 1):
            g.clear(x, y + i)
            if x == cx - half and half:
                ch, role = '\\', 'r'
            elif x == cx + half and half:
                ch, role = '/', 'r'
            else:
                ch, role = rnd.choice('#▓▒#V' if i < rows - 1 else "V':"), 'y'
                if ch == '▓':
                    ch = '▒'
            g.put(x, y + i, ch, role)
    g.under(cx - 1 + (f // 2) % 3, y + rows, "'", 'y')


def rocket(g, f, cx, nose, hw, body, flame):
    top = nose + round(.6 * wave(f, 1))
    g.put(cx, top, '▲', 'r')
    for i in range(1, hw + 1):
        for x in range(cx - i, cx + i + 1):
            g.clear(x, top + i)
        g.put(cx - i, top + i, '╱', 'r')
        g.put(cx + i, top + i, '╲', 'r')
    b = top + hw + 1
    for y in range(b, b + body):
        for x in range(cx - hw, cx + hw + 1):
            g.clear(x, y)
        g.put(cx - hw, y, '│', 't')
        g.put(cx + hw, y, '│', 't')
    if body >= 9:
        g.put(cx - 2, b + 1, '╭───╮', 'c'); g.put(cx - 2, b + 2, '│ ○ │', 'c'); g.put(cx - 2, b + 3, '╰───╯', 'c')
        g.put(cx - hw + 1, b + 5, '═' * (2 * hw - 1), 'r')
        g.put(cx - 1, b + 7, 'T B', 'a')
        if body >= 12:
            g.put(cx - hw + 1, b + body - 2, '─' * (2 * hw - 1), 'd')
    elif body >= 6:
        g.put(cx - 1, b + 1, '(○)', 'c')
        g.put(cx - hw + 1, b + 3, '═' * (2 * hw - 1), 'r')
        g.put(cx - 1, b + 4, 'T B', 'a')
    else:
        g.put(cx - 1, b, '(○)', 'c')
        g.put(cx - 1, b + 2, 'T B', 'a')
    fins = min(hw, body - 1)
    for k in range(fins):
        y = b + body - fins + k
        g.put(cx - hw - 1 - k, y, '╱', 'r')
        g.put(cx + hw + 1 + k, y, '╲', 'r')
        if k == fins - 1:
            g.put(cx - hw - k, y, '_' * k, 'r')
            g.put(cx + hw + 1, y, '_' * k, 'r')
    n = b + body
    g.put(cx - hw, n, '▔╲' + '▄' * (2 * hw - 3) + '╱▔', 'd')
    flames(g, f, cx, n + 1, hw, flame)


def tower(g, f, x, top, bottom):
    g.put(x + 1, top - 1, '●' if f % 20 < 12 else '○', 'r')
    g.put(x, top, '┌┬┐', 'd')
    for y in range(top + 1, bottom):
        g.put(x, y, '├╳┤', 'd')
    for y in (top + 2, top + (bottom - top) // 2):
        g.put(x + 3, y, '──', 'd')


def stars(g, f, n, rows, seed):
    rnd = random.Random(seed)
    for i in range(n):
        x, y = rnd.randrange(g.w), rnd.randrange(rows)
        if g.free(x, y):
            ch, role = rnd.choice(".·.'·"), rnd.choice('dffd')
            if i % 5 == 0:
                ch, role = ('+', 't') if wave(f, 1, i) > .3 else ('·', 'd')
            g.put(x, y, ch, role)


def pad(g, cx, half, y):
    for x in range(g.w):
        if g.free(x, y):
            g.put(x, y, '▔', 'd' if abs(x - cx) <= half else 'f')
        if g.free(x, y + 1) and x % 4 == 1:
            g.put(x, y + 1, '.', 'f')


def full(f):
    g = G(104, 30)
    stars(g, f, 90, 24, 5)
    for x, y, w in [(6, 25, 13), (86, 24, 12)]:
        g.put(x, y, '╭' + '─' * (w - 2) + '╮', 'd')
        for k in (1, 2):
            g.put(x, y + k, '│', 'd'); g.put(x + w - 1, y + k, '│', 'd')
        g.put(x + 2, y + 1, '▪  ▪  ▪'[:w - 4], 'y')
    puffs(g, f, [(45.5, 27, 8.5), (50, 26.2, 10), (58, 26.4, 10), (62, 27.2, 7), (42, 27.8, 5), (64.5, 27.8, 4.5), (54, 27.6, 11)])
    tower(g, f, 38, 9, 28)
    rocket(g, f, 54, 1, 4, 13, 6)
    pad(g, 54, 14, 28)
    return g


def large(f):
    g = G(72, 22)
    stars(g, f, 60, 17, 9)
    puffs(g, f, [(30, 19.6, 8), (35, 18.8, 10), (43, 19, 10), (48, 19.8, 7), (26, 20.2, 4.5), (51.5, 20.4, 4)])
    tower(g, f, 26, 6, 20)
    rocket(g, f, 39, 1, 4, 9, 4)
    pad(g, 39, 13, 20)
    return g


def small(f):
    g = G(34, 12)
    stars(g, f, 22, 8, 4)
    puffs(g, f, [(14, 10.4, 5), (19, 10, 6), (24, 10.6, 4.6), (10, 11, 3.5)])
    tower(g, f, 8, 3, 11)
    rocket(g, f, 19, 1, 2, 4, 2)
    pad(g, 19, 9, 11)
    return g


LETTERS = {
    'N': ['╔╗  ╦', '║╚╗ ║', '║ ╚╗║', '║  ╚╣', '╩   ╩'],
    'I': ['╔╦╗', ' ║ ', ' ║ ', ' ║ ', '╚╩╝'],
    'G': ['╔════╗', '║     ', '║  ══╗', '║    ║', '╚════╝'],
    'H': ['╦    ╦', '║    ║', '╠════╣', '║    ║', '╩    ╩'],
    'T': ['╔══╦══╗', '   ║   ', '   ║   ', '   ║   ', '   ╩   '],
    'S': ['╔════╗', '║     ', '╚════╗', '     ║', '╚════╝'],
    'F': ['╔════╗', '║     ', '╠═══  ', '║     ', '╩     '],
}


def masthead(f):
    g = G(36, 11)
    for row, word, role in [(0, 'NIGHT', 't'), (6, 'SHIFT', 'a')]:
        x = 0
        for ch in word:
            for j, part in enumerate(LETTERS[ch]):
                g.put(x, row + j, part, role)
            x += len(LETTERS[ch][0]) + 1
    return g


NOTE = 'A rocket leaving a lit pad.'
for pid, size, draw, fall in [('rocket-liftoff', 'full', full, 'rocket-liftoff-large'),
                              ('rocket-liftoff-large', 'large', large, 'rocket-liftoff-small'),
                              ('rocket-liftoff-small', 'small', small, None)]:
    live(pid, 'Rocket lift-off', 'neutral', size, 'line-drawing', frames=FRAMES, ms=150, packed=True, note=NOTE,
         techniques=['line-drawing', 'braille'], fallback=fall)(moving(draw))


@piece('headline-night-shift', 'Night shift headline', 'neutral', 'small', 'line-drawing', bg='any',
       dims=(36, 11), note='Big letters: NIGHT SHIFT.')
def headline(W, H):
    return masthead(0).layer()
