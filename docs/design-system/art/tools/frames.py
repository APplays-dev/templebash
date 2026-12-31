"""the frames of a moving piece, in the two ways a file can hold them.

A frame after the first is either whole, {"lines": [...], "roles": [...]}, or packed against the frame before it,
{"changed": [[row, line, roles], ...]}: only the rows that differ, each with its new line and roles. A piece may mix
both. lib.py, validate.py and view.py use this module; the program reads the two ways for its built-in pieces only,
in crates/tb-core/src/art.rs."""


def pack(frames):
    """frames: [(lines, roles), ...], the first included. The entries to store for every frame after the first."""
    out = []
    for (a, b), (c, d) in zip(frames, frames[1:]):
        out.append({"changed": [[y, c[y], d[y]] for y in range(len(c)) if (a[y], b[y]) != (c[y], d[y])]})
    return out


def unpack(piece):
    """every frame of a piece as (lines, roles), the first included, whichever way the file holds them"""
    out = [(piece["lines"], piece["roles"])]
    for fr in piece.get("frames", []):
        if "changed" in fr:
            lines, roles = list(out[-1][0]), list(out[-1][1])
            for y, line, role in fr["changed"]:
                lines[y], roles[y] = line, role
            out.append((lines, roles))
        else:
            out.append((fr["lines"], fr["roles"]))
    return out
