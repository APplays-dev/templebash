"""Temple lake: a lit colonnade on a shore at night, mirrored in still water."""
import math, random
from build import live
from gridkit import G, FRAMES, moving, wave



def slope(n, rising):
    out = ''
    for k in range(n):
        t = k / max(n - 1, 1)
        out += '_' if t < .34 else '.' if t < .56 else '-' if t < .8 else "'"
    return out if rising else out[::-1]


class Temple:
    def __init__(s, cx, top, n, bay, cbay, shafts, steps, ped=3):
        s.top, s.ped, s.shafts, s.steps = top, ped, shafts, steps
        bays = [bay] * (n - 1)
        bays[(n - 1) // 2] = cbay
        s.total = 3 * n + sum(bays)
        s.x0 = cx - s.total // 2
        s.cols, s.bays, x = [], [], s.x0
        for i in range(n):
            s.cols.append(x)
            x += 3
            if i < n - 1:
                s.bays.append((x, bays[i]))
                x += bays[i]
        s.x1 = s.x0 + s.total  # first cell past the colonnade
        s.cx = s.x0 + s.total // 2
        s.cornice = top + ped
        s.base = s.cornice + 2 + shafts
        s.water = s.base + steps + 1

    def draw(s, g, f):
        # pediment: two shallow slopes to an acroterion
        half = s.total // 2 + 2
        left, right = s.cx - half, s.cx + half + (s.total % 2)
        edges = [round(half * i / s.ped) for i in range(s.ped + 1)]
        mid = (left + right) // 2
        for i in range(s.ped):
            y = s.top + i
            a, b = edges[i], edges[i + 1]
            g.put(mid - b, y, slope(b - a, True), 't')
            g.put(right - left - half + left + a, y, slope(b - a, False), 't')
        g.put(mid - 1, s.top, "'▲'", 'y')
        g.put(mid - 1, s.top + s.ped - 1, '(o)', 'y')
        g.put(mid - 7, s.top + s.ped - 1, '· ·', 'd')
        g.put(mid + 5, s.top + s.ped - 1, '· ·', 'd')
        # entablature with a triglyph over every column
        c = s.cornice
        g.put(s.x0 - 2, c, '╘' + '═' * (s.total + 2) + '╛', 't')
        for x in s.cols:
            g.put(x, c, '╪╪╪', 't')
        for x in s.cols:
            g.put(x, c + 1, '▀█▀', 't')
            for y in range(c + 2, s.base):
                g.put(x, y, '│││', 't')
            g.put(x, s.base, '▄█▄', 't')
        # warm light between the columns; each bay breathes on its own
        for i, (x, w) in enumerate(s.bays):
            centre = i == len(s.bays) // 2
            level = wave(f, 1 + i % 2, i * 2.1)
            for y in range(c + 2, s.base + 1):
                if centre:
                    g.put(x, y, '░' + '▒' * (w - 2) + '░', 'y')
                else:
                    bright = level > .7 and y >= s.base - 1
                    g.put(x, y, ('▒' if bright else '░') * w, 'y')
            g.put(x + (w - 1) // 2, c + 1, '•' if centre else '·', 'y' if centre or level > -.5 else 'd')
            if centre:
                g.put(x + (w - 1) // 2 + 1, c + 1, '•', 'y')
        # steps down to the water
        for k in range(s.steps):
            y = s.base + 1 + k
            spread = 2 + 3 * (k + 1)
            g.put(s.x0 - spread, y, '▀' * (s.total + 2 * spread), 't' if k == 0 else 'd')

    def reflect(s, g, f, rows):
        for j in range(rows):
            y = s.water + j
            dx = round(wave(f, 1, j * 1.9) * (1 if j else .6))

            def mark(x, text, role, gap=0):
                for i, ch in enumerate(text):
                    if ch != ' ' and not (gap and (x + i + 3 * j) % gap == 0):
                        g.put(x + i + dx, y, ch, role)
            if j == 0:
                mark(s.x0 - 7, '▔' * (s.total + 14), 'd', gap=5)
                for x, w in s.bays:
                    mark(x, '▔' * w, 'y')
            elif j < 4:
                for x in s.cols:
                    mark(x, ' ¦ ', 't' if j == 1 else 'd')
                for i, (x, w) in enumerate(s.bays):
                    body = '=' * w if j == 1 else ('-' * w if j == 2 else ' ' + '-' * (w - 2) + ' ')
                    mark(x, body, 'y', gap=0 if j == 1 else 4)
            elif j == 4:
                mark(s.x0 - 2, '═' * (s.total + 4), 'd', gap=3)
            else:
                # the pediment, upside down and breaking up
                i = s.ped - 1 - (j - 5)
                if i >= 0:
                    half = s.total // 2 + 2
                    a, b = round(half * i / s.ped), round(half * (i + 1) / s.ped)
                    mark(s.cx - b, "'-.__"[:b - a].ljust(b - a, '_'), 'f')
                    mark(s.cx + a, "__.-'"[-(b - a):].rjust(b - a, '_'), 'f')


def ridge(g, x0, x1, y_base, peaks, role, fill):
    """a thin braille skyline over the columns x0..x1; `peaks` are (column, rows high, half width)"""
    dots = []
    last = None
    for dx in range(2 * x0, 2 * x1):
        x = dx / 2
        h = 0
        for px, ph, pw in peaks:
            t = abs(x - px) / pw
            if t < 1:
                h = max(h, ph * (1 - t ** 1.35))
        h += .16 * math.sin(x * .9) + .11 * math.sin(x * 2.3 + 1)
        y = int(round(y_base * 4 - 1 - max(h, 0) * 4))
        for yy in range(min(y, last if last is not None else y), max(y, last if last is not None else y) + 1):
            dots.append((dx, yy))
        if fill:
            for yy in range(y + 4, y_base * 4 - 2, 4):
                if (dx + yy // 4 * 3) % 7 == 0:
                    dots.append((dx, yy))
        last = y
    g.braille(dots, role)


def cypress(g, cx, top, bottom):
    dots = []
    y0, y1 = top * 4, bottom * 4 + 3
    for y in range(y0, y1 + 1):
        t = (y - y0) / (y1 - y0)
        half = 2.6 * math.sin(math.pi * min(.94, t * .82 + .06)) ** .8
        for x in range(int(cx * 2 + 1 - half - 1), int(cx * 2 + 1 + half + 2)):
            if abs(x - (cx * 2 + .5)) <= half and (y > y1 - 3 and abs(x - (cx * 2 + .5)) > 1) is False:
                if (x * 3 + y * 5) % 11:
                    dots.append((x, y))
    g.braille(dots, 'a', over=1)


def stars(g, f, n, rows, seed, keep_out=()):
    rnd = random.Random(seed)
    for i in range(n):
        for _ in range(20):
            x, y = rnd.randrange(1, g.w - 1), rnd.randrange(rows)
            if g.free(x, y) and g.free(x - 1, y) and g.free(x + 1, y) and not any(a <= x < b and y >= t for a, b, t in keep_out):
                role = rnd.choice('dffd')
                ch = rnd.choice(".·.'·.+")
                if i % 6 == 0:
                    ch, role = '*' if wave(f, 1, i) > .5 else '+', 't' if wave(f, 1, i) > .5 else 'd'
                g.put(x, y, ch, role)
                break


def sailboat(g, x, water, f):
    dx = round(wave(f, 1, 1.0))
    g.put(x + dx + 3, water - 1, '|\\', 't')
    g.put(x + dx + 3, water, '|_\\', 't')
    g.put(x + dx + 1, water + 1, '\\_____/', 't')
    g.put(x + dx + 2, water, '▪', 'y')
    g.put(x + dx + 2, water + 2, '¦', 'y')


def lantern(g, x, y, f, phase):
    x += round(1.4 * wave(f, 1, phase))
    for i, (ch, role) in enumerate((('●', 'y'), ('¦', 'y'), ("'", 'd'))):
        g.clear(x - 1, y + i, 3)
        g.put(x, y + i, ch, role)


def calm_water(g, f, top, seed, n):
    rnd = random.Random(seed)
    for i in range(n):
        y = rnd.randrange(top, g.h)
        x = rnd.randrange(0, g.w - 6)
        text = rnd.choice(['~  ~', '---', '- -', '~~', '──', '-  - -', '~'])
        role = rnd.choice('cffcd')
        dx = round(wave(f, 1, i * .8))
        if all(g.free(x + k + dx, y) for k in range(-2, len(text) + 2)):
            g.put(x + dx, y, text, role)


def shore(g, water):
    """the far bank: a low dotted line wherever nothing else stands"""
    y = water - 1
    for x in range(g.w):
        if g.free(x, y):
            g.put(x, y, '▁', 'f')


def hero_a(f, sky=6, below=5):
    """temple right of centre, hills and a sail to the left"""
    g = G(104, sky + 15 + below)
    t = Temple(61, sky, 6, 4, 6, 3, 2)
    w = t.water
    t.draw(g, f)
    cypress(g, t.x0 - 7, sky + 4, w - 2)
    cypress(g, t.x0 - 11, sky + 6, w - 2)
    cypress(g, t.x1 + 7, sky + 5, w - 2)
    ridge(g, 0, t.x0 - 13, w, [(8, 4.6, 16), (23, 3.0, 13)], 'd', True)
    ridge(g, t.x1 + 10, 104, w, [(99, 4.2, 14), (90, 2.2, 8)], 'd', True)
    shore(g, w)
    t.reflect(g, f, 4 + below)
    sailboat(g, 9, w, f)
    for x, y, p in [(92, w, 0.0), (98, w + 1, 2.2), (27, w + 1, 4.0)]:
        lantern(g, x, y, f, p)
    calm_water(g, f, w, 5, 60 + 8 * below)
    stars(g, f, 34 + 3 * sky, sky + 6, 11, keep_out=[(t.x0 - 5, t.x1 + 5, sky)])
    return g


def large(f):
    g = G(72, 22)
    t = Temple(43, 4, 6, 3, 5, 3, 2)
    w = t.water
    t.draw(g, f)
    cypress(g, t.x0 - 7, 8, w - 2)
    cypress(g, t.x1 + 7, 9, w - 2)
    ridge(g, 0, t.x0 - 9, w, [(5, 4.2, 11), (15, 2.6, 9)], 'd', True)
    ridge(g, t.x1 + 9, 72, w, [(70, 3.4, 9)], 'd', True)
    shore(g, w)
    t.reflect(g, f, 7)
    sailboat(g, 4, w, f)
    for x, y, p in [(66, w + 1, 0.0), (15, w + 3, 2.2)]:
        lantern(g, x, y, f, p)
    calm_water(g, f, w, 5, 46)
    stars(g, f, 40, 10, 11, keep_out=[(t.x0 - 4, t.x1 + 4, 4)])
    return g


def small(f):
    g = G(34, 12)
    t = Temple(17, 0, 4, 3, 4, 2, 1)
    w = t.water
    t.draw(g, f)
    cypress(g, 1, 4, w - 2)
    cypress(g, 32, 5, w - 2)
    shore(g, w)
    t.reflect(g, f, 3)
    lantern(g, 2, w, f, 0.0)
    calm_water(g, f, w, 4, 14)
    stars(g, f, 10, 4, 2, keep_out=[(t.x0 - 4, t.x1 + 4, 0)])
    return g


NOTE = 'A lit temple on a shore at night, mirrored in the lake.'
for pid, size, draw, fall, dims in [('temple-lake', 'full', hero_a, 'temple-lake-large', (104, 26)),
                                    ('temple-lake-large', 'large', large, 'temple-lake-small', (72, 22)),
                                    ('temple-lake-small', 'small', small, None, (34, 12))]:
    live(pid, 'Temple lake', 'neutral', size, 'line-drawing', frames=FRAMES, ms=150, packed=True, note=NOTE,
         techniques=['line-drawing', 'braille'], fallback=fall, dims=dims)(moving(draw))
