"""validate every piece listed in ../index.json: python3 validate.py
checks: json shape, ids, theme/size classes, widths, single-width characters, roles, fallbacks"""
import json, os, sys, unicodedata
import frames as frames_of

HERE = os.path.dirname(os.path.abspath(__file__))
ART = os.path.join(HERE, "..")
ROLES = set("tdfargybmc")
THEMES = {"daylight", "midnight", "organic", "mars", "forest", "neutral"}
SIZES = {"small": (1, 38, 1, 13), "large": (56, 82, 16, 25), "full": (98, 112, 25, 33)}
# a master is the large drawing that the app makes other sizes and crops from
MASTER = (150, 170, 40, 48)
TECHNIQUES = {"ascii-shading", "braille", "block-shading", "line-drawing"}
BG = {"dark", "light", "any"}
RANK = {"small": 0, "large": 1, "full": 2}


def bad_char(c):
    o = ord(c)
    if o < 0x20 or o == 0x7F or 0x80 <= o < 0xA0:
        return "control character"
    cat = unicodedata.category(c)
    if cat in ("Mn", "Me", "Cf", "Cc", "Cs", "Co", "Zl", "Zp"):
        return "combining, format or private character"
    if unicodedata.east_asian_width(c) in ("W", "F"):
        return "wide character"
    if c in "\u00a0\u2028\u2029":
        return "non-plain space"
    return None


def bad_frame(g, rows):
    """what is wrong with the shape of a frame after the first, or None: whole, or packed against the one before"""
    if set(g) == {"lines", "roles"}:
        return None
    if set(g) != {"changed"} or not isinstance(g["changed"], list):
        return "is neither whole (lines, roles) nor packed (changed)"
    at = -1
    for row in g["changed"]:
        if not (isinstance(row, list) and len(row) == 3 and isinstance(row[0], int)
                and isinstance(row[1], str) and isinstance(row[2], str)):
            return "has a changed row that is not [row, line, roles]"
        if not at < row[0] < rows:
            return f"lists row {row[0]} out of order or past the {rows} rows"
        at = row[0]
    return None


def main():
    errs = []
    idx = json.load(open(os.path.join(ART, "index.json"), encoding="utf-8"))
    ids = {}
    total = 0
    for e in idx["pieces"]:
        ids[e["id"]] = e
    if len(ids) != len(idx["pieces"]):
        errs.append("duplicate ids in index")
    files = set(os.listdir(os.path.join(ART, "pieces")))
    listed = {os.path.basename(e["file"]) for e in idx["pieces"]}
    for f in sorted(files - listed):
        errs.append(f"pieces/{f} is not in index.json")
    cells = 0
    for e in idx["pieces"]:
        pid = e["id"]
        path = os.path.join(ART, e["file"])
        if not os.path.exists(path):
            errs.append(f"{pid}: file missing"); continue
        raw = open(path, "rb").read()
        total += len(raw)
        if b"\t" in raw or b"\r" in raw:
            errs.append(f"{pid}: tab or carriage return in file")
        p = json.loads(raw.decode("utf-8"))
        for k in ("id", "name", "theme", "size", "technique", "techniques", "columns", "rows", "lines", "roles", "fallback", "bg"):
            if k not in p:
                errs.append(f"{pid}: missing key {k}")
        for k in ("id", "name", "theme", "size", "technique", "columns", "rows", "fallback", "bg"):
            if p.get(k) != e.get(k):
                errs.append(f"{pid}: index and file disagree on {k}")
        if p["id"] + ".json" != os.path.basename(path):
            errs.append(f"{pid}: file name differs from id")
        if p["theme"] not in THEMES:
            errs.append(f"{pid}: unknown theme {p['theme']}")
        if p["bg"] not in BG:
            errs.append(f"{pid}: bad bg")
        if p["technique"] not in TECHNIQUES or not set(p["techniques"]) <= TECHNIQUES or p["technique"] not in p["techniques"]:
            errs.append(f"{pid}: technique names {p['technique']} {p['techniques']}")
        master = pid.endswith("-master")
        w0, w1, h0, h1 = MASTER if master else SIZES.get(p["size"], (0, 0, 0, 0))
        if not (w0 <= p["columns"] <= w1 and h0 <= p["rows"] <= h1):
            errs.append(f"{pid}: {p['columns']}x{p['rows']} outside the {p['size']} range")
        later = p.get("frames", [])
        if bool(later) != bool(p.get("frame_ms")) or (later and not 80 <= p["frame_ms"] <= 1000):
            errs.append(f"{pid}: a moving piece needs frames and a frame_ms from 80 to 1000")
        if e.get("frames", 1) != len(later) + 1:
            errs.append(f"{pid}: index and file disagree on frames")
        shape = [bad_frame(g, p["rows"]) for g in later]
        for k, why in enumerate(shape):
            if why:
                errs.append(f"{pid}: frame {k + 1} {why}")
        if any(shape):
            continue
        grids = frames_of.unpack(p)
        if any(len(g) != p["rows"] for pair in grids for g in pair):
            errs.append(f"{pid}: line count differs from rows")
        for y, (ln, rl) in ((y, row) for g in grids for y, row in enumerate(zip(*g))):
            if len(ln) != p["columns"]:
                errs.append(f"{pid}: line {y} has {len(ln)} cells, declared {p['columns']}")
            if len(rl) != len(ln):
                errs.append(f"{pid}: roles line {y} has {len(rl)} cells, line has {len(ln)}")
            for x, c in enumerate(ln):
                why = bad_char(c)
                if why:
                    errs.append(f"{pid}: ({x},{y}) U+{ord(c):04X} {why}")
                r = rl[x] if x < len(rl) else "?"
                if c == " " and r != ".":
                    errs.append(f"{pid}: ({x},{y}) space must have role '.'")
                elif c != " " and r not in ROLES:
                    errs.append(f"{pid}: ({x},{y}) {c!r} has role {r!r}")
            cells += len(ln)
        # not a solid picture: no piece may be mostly full or shade blocks
        flat = "".join(p["lines"])
        dense = sum(flat.count(ch) for ch in "█▓")
        if dense > 0.06 * len(flat):
            errs.append(f"{pid}: {dense} solid block cells, too filled")
        fb = p["fallback"]
        if master:
            if p.get("frames"):
                errs.append(f"{pid}: a master does not move")
            if fb not in ids or ids[fb]["name"] != p["name"] or ids[fb]["columns"] >= p["columns"]:
                errs.append(f"{pid}: fallback {fb!r} is not a smaller drawing of the same name")
        elif p["size"] == "small":
            if fb is not None:
                errs.append(f"{pid}: a small piece has no smaller fallback, use null")
        else:
            if fb not in ids:
                errs.append(f"{pid}: fallback {fb!r} not in the index")
            elif RANK[ids[fb]["size"]] > RANK[p["size"]]:
                errs.append(f"{pid}: fallback {fb} is of a larger size")
            elif ids[fb]["columns"] >= p["columns"]:
                errs.append(f"{pid}: fallback {fb} is not narrower")
            if p["size"] == "full" and fb in ids and ids[fb]["size"] == "full":
                errs.append(f"{pid}: a full piece needs a small or large fallback")
    sizes = {}
    for e in idx["pieces"]:
        sizes[(e["theme"], e["size"])] = sizes.get((e["theme"], e["size"]), 0) + 1
    for e in errs[:80]:
        print("ERROR", e)
    print(f"{len(idx['pieces'])} pieces, {cells} cells, {total} bytes, {len(errs)} errors")
    for k in sorted(sizes):
        print(" ", k[0], k[1], sizes[k])
    return 1 if errs else 0


if __name__ == "__main__":
    sys.exit(main())
