"""Mars windmill: a three-blade mill in braille on a lattice tower, under two moons."""
import math, random
from build import live
from gridkit import G, FRAMES, moving


def disc(cx, cy, rx, ry, holes=(), lumps=()):
    out = []
    for y in range(int(cy - ry) - 2, int(cy + ry) + 3):
        for x in range(int(cx - rx) - 2, int(cx + rx) + 3):
            a = math.atan2(y - cy, x - cx)
            k = 1 + sum(amp * math.sin(n * a + p) for n, amp, p in lumps)
            if ((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2 <= k * k:
                if not any((x - hx) ** 2 + (y - hy) ** 2 <= hr * hr for hx, hy, hr in holes):
                    out.append((x, y))
    return out


def rotor(cx, cy, length, root, tip, turn):
    """dots of three tapered blades; `turn` degrees from one blade straight up"""
    dots = set()
    for k in range(3):
        a = math.radians(-90 + turn % 120 + 120 * k)
        ux, uy = math.cos(a), math.sin(a)
        for y in range(int(cy - length) - 2, int(cy + length) + 3):
            for x in range(int(cx - length) - 2, int(cx + length) + 3):
                along = (x - cx) * ux + (y - cy) * uy
                side = -(x - cx) * uy + (y - cy) * ux
                if 1.5 <= along <= length:
                    t = along / length
                    # the chord is widest a third of the way out, all on the trailing side
                    wide = root * min(1, t * 3.2) if t < .34 else root + (tip - root) * (t - .34) / .66
                    if -.55 <= side <= wide:
                        dots.add((x, y))
    return dots


def dust(g, f, rows, period, seed):
    """streaks blown to the right: one cell every second frame, repeating every `period` cells"""
    for y, motif, role in rows:
        for x in range(g.w):
            ch = motif.ljust(period)[(x - f // 2 + seed * y) % period]
            if ch != ' ' and g.free(x, y):
                g.put(x, y, ch, role)


def small(f):
    g = G(32, 9)
    for x, y, ch in [(1, 0, '.'), (17, 0, "'"), (28, 0, '.'), (2, 3, '+'), (20, 3, '.'), (31, 4, "'")]:
        g.put(x, y, ch, 'f')
    # Phobos, lumpy with a crater, and little Deimos
    g.braille(disc(46.5, 4.6, 4.6, 3.6, holes=[(45, 4, 1.3), (49, 6, .6)], lumps=[(2, .09, .6), (3, .08, 2)]), 't')
    g.braille(disc(57.5, 10.5, 1.6, 1.6), 'd')
    # far mesa and ridge
    g.put(0, 5, '_.-.', 'r'); g.put(0, 6, '    `-._', 'r')
    g.put(19, 4, '_____', 'r'); g.put(18, 5, '/ :  \\_', 'r'); g.put(16, 6, "_/ :  '  `\\_", 'r')
    g.put(28, 6, '_/\\_', 'r')
    # tower
    g.put(10, 4, '||', 'd'); g.put(10, 5, '/XX\\', 'd'); g.put(9, 6, '/_XX_\\', 'd'); g.put(8, 7, '_/ /\\ \\_', 'd')
    # habitat dome with its lamp
    g.put(23, 6, '.-"-.', 't'); g.put(22, 7, '/  ', 't'); g.put(27, 7, ' \\', 't')
    g.put(25, 7, '•', 'a' if f < 28 else 'd')
    # ground: horizon, craters, rocks
    for x in range(32):
        if g.free(x, 7):
            g.put(x, 7, '_', 'y')
    g.put(2, 7, '▲', 'r')
    g.put(2, 8, '\\__,/', 'y'); g.put(17, 8, '(___)', 'y'); g.put(29, 8, '▴', 'r')
    dust(g, f, [(8, '.  -~-   ·  .   -  ', 'r')], 20, 0)
    # rotor last: it stands in front of the tower and the sky
    g.braille(rotor(21.5, 14, 13.6, 4.2, 1.0, 240 * f / FRAMES), 't', over=4)
    g.put(10, 3, '()', 't')
    return g


def large(f):
    g = G(72, 22)
    rnd = random.Random(7)
    for _ in range(46):
        x, y = rnd.randrange(72), rnd.randrange(11)
        g.put(x, y, rnd.choice(".·'`."), rnd.choice('ffd'))
    g.put(4, 3, '+', 'd'); g.put(66, 8, '+', 'f')
    g.braille(disc(73, 11, 8.5, 6.8, holes=[(70, 9.5, 2.4), (76, 13, 1.6), (75, 7, .9)], lumps=[(2, .08, .6), (3, .07, 2), (5, .03, 1)]), 't')
    g.braille(disc(78, 34, 2.6, 2.3, lumps=[(3, .08, 1)]), 'd')
    # far mesa behind the dome, ridge behind the mill
    mesa = [
        (11, 47, "____________"),
        (12, 45, "_/   :    '  \\_"),
        (13, 43, "_/  '  :     :   \\__"),
        (14, 39, "__.-'  :     :   '    : \\._"),
        (15, 35, "_.-'   '     :     :      '    `-._   _/\\_"),
    ]
    for y, x, s in mesa:
        g.put(x, y, s, 'r')
    g.put(0, 13, "   _/\\_", 'r'); g.put(0, 14, "_-'    `-.   __", 'r'); g.put(0, 15, "   :      `-'  `-._", 'r')
    # lattice tower: two tapering legs with cross braces
    for y in range(10, 19):
        half = 1 + (y - 10) * 0.55
        l, r = round(23.5 - half), round(23.5 + half)
        g.put(l, y, ' ' * (r - l + 1), 'd')
        for x in range(l, r + 1):
            g.c[y][x], g.r[y][x] = ' ', '.'
        g.put(l, y, '/' if y > 11 else '|', 'd'); g.put(r, y, '\\' if y > 11 else '|', 'd')
        inner = r - l - 1
        if inner > 0:
            if y % 2:
                g.put(l + 1, y, '_' * inner, 'd')
            else:
                g.put(l + 1 + (inner - 2) // 2, y, '><', 'd')
    # habitat: dome, airlock, antenna and lamp
    g.put(58, 12, '•', 'a' if f < 28 else 'd')
    g.put(58, 13, '|', 'd'); g.put(58, 14, '|', 'd')
    g.put(52, 15, '_.--"""--._', 't')
    g.put(50, 16, ".'  .--.     `.", 't')
    g.put(49, 17, '/   |▪▪|   __   \\', 't')
    g.put(44, 18, '[===]|____|__|__|___|', 't')
    g.put(50, 17, '  ', 't'); g.put(54, 17, '▪▪', 'y')
    # ground: horizon, craters, boulders, grain
    for x in range(72):
        if g.free(x, 18):
            g.put(x, 18, '_', 'y')
    g.put(10, 19, '_.---._', 'y'); g.put(9, 20, "(  .:.  )", 'y'); g.put(10, 21, "`-----'", 'y')
    g.put(33, 20, '.-""-.', 'y'); g.put(32, 21, "(__::__)", 'y')
    g.put(62, 20, '_..._', 'y'); g.put(61, 21, "(_.:._)", 'y')
    g.put(14, 17, ' /\\ ', 'r'); g.put(14, 18, '/__\\', 'r'); g.put(68, 18, '/^\\', 'r')
    g.put(27, 19, '▲', 'r'); g.put(46, 21, '▴', 'r')
    for x, y in [(13, 20), (19, 19), (29, 21), (42, 19), (53, 20), (58, 19), (70, 21), (0, 19)]:
        g.put(x, y, rnd.choice(',:.'), 'r')
    dust(g, f, [(17, '                    ', 'y'), (19, '  -~~-      ·   .   ', 'y'),
                (20, '        .  ·     -~ ', 'r'), (21, ' ·    -        ~-.  ', 'y')], 20, 7)
    g.braille(rotor(47, 36, 35, 8.5, 1.2, 240 * f / FRAMES), 't', over=4)
    g.put(23, 9, '()', 't')
    return g


NOTE = 'A windmill turning in the dust under two moons.'
for pid, size, draw, fall, dims in [('mars-windmill-small', 'small', small, None, (32, 9)),
                                    ('mars-windmill', 'large', large, 'mars-windmill-small', (72, 22))]:
    live(pid, 'Mars windmill', 'mars', size, 'braille', frames=FRAMES, ms=150, packed=True, note=NOTE,
         techniques=['braille', 'line-drawing'], fallback=fall, dims=dims)(moving(draw))
