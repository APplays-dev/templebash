# templebash start-screen art

A library of original pictures drawn with text characters, as plain files. The clickable preview
(`../preview/index.html`) and later the Rust app both load the same files. Nothing here is a bitmap:
every piece is characters on a grid, coloured by theme role.

```
art/
  index.json          list of every piece (small, no lines)
  palettes.json       the eight theme palettes the contact sheets use (a copy, the app owns the real ones)
  pieces/<id>.json    one piece each
  tools/              the generator, validator and contact-sheet scripts
```

## A piece

```json
{
 "id": "midnight-moon-mountains",
 "name": "Moon over mountains",
 "theme": "midnight",
 "size": "full",
 "technique": "ascii-shading",
 "techniques": ["ascii-shading", "line-drawing"],
 "bg": "dark",
 "columns": 104,
 "rows": 30,
 "fallback": "midnight-moon-mountains-large",
 "note": "",
 "lines": ["...", "..."],
 "roles": ["...", "..."]
}
```

| key | meaning |
|---|---|
| `id` | unique, same as the file name, lower case with dashes |
| `theme` | `daylight`, `midnight`, `organic`, `mars`, `forest`, or `neutral` (works in any theme) |
| `size` | `small` (up to 36 x 12), `large` (about 60-80 x 18-24), `full` (about 100-110 x 26-32, fills the first view above the prompt). Masters are larger, see below |
| `technique` | main method: `ascii-shading`, `braille`, `block-shading` or `line-drawing`. `techniques` lists every method used, the main one first |
| `bg` | the background the piece was tuned for: `dark`, `light` or `any`. Tone-shaded pieces read inverted on the wrong one, so the app offers a piece first in its own theme |
| `columns`, `rows` | the grid. Every entry of `lines` has exactly `columns` cells, and there are exactly `rows` of them |
| `fallback` | id of a narrower piece to use when the window is narrower than `columns` (or too short for `rows`). Full pieces fall back to a large or small one, large to a small one or to a narrower large one, small has `null` |
| `lines` | the characters, one string per row |
| `roles` | same shape as `lines`: one role character per cell |
| `frame_ms` | only in a moving piece: how long each frame shows, in milliseconds |
| `frames` | only in a moving piece: the frames after the first. They repeat without end, so the last must lead into the first. A frame is whole (its own `lines` and `roles` of the piece's size) or packed, see below |

### Packed frames

A long piece stores each frame after the first as only the rows that changed from the frame before it:

```json
"frames": [
  {"changed": [[12, "line of 104 cells", "roles of 104 cells"], [13, "...", "..."]]},
  {"lines": ["...", "..."], "roles": ["...", "..."]}
]
```

`changed` lists `[row, line, roles]` with the rows in ascending order; every other row is as in the frame before
(the first frame is `lines` and `roles` of the piece). A frame can also be whole, so one piece may mix both.
Register a piece with `live(..., packed=True)` and `build.py` writes it this way; without it the frames are whole,
which is how the older pieces are stored. `tools/frames.py` packs and unpacks, `validate.py` checks both forms and the
app expands them when it loads the library. Use it for any piece of more than a few dozen frames.

### Characters

One code point is one cell. Only single-width characters: ASCII, Latin-1, box drawing, block elements,
a few geometric shapes, and braille (U+2800 to U+28FF). No tabs, no control or combining characters, no
emoji, no wide (CJK or emoji width) characters. A space is an empty cell: it draws nothing and the
window background shows through. Block elements and box drawing have ambiguous width in some East Asian
terminal settings; the app treats them as one cell.

JetBrains Mono, the preview's font, has no braille glyphs, so braille falls back to another font. Draw
braille cells one cell wide (the preview wraps each in a one-character box, as it does for its own
braille graphs) and never rely on its look matching the surrounding text.

### Roles

Colour is never stored. Each cell names a role and the active theme supplies the colour:

| role | theme token | use |
|---|---|---|
| `t` | text | main strokes and bright areas |
| `d` | dim | secondary strokes, shading |
| `f` | faint | far-off things, haze, the quietest marks |
| `a` | accent | the one highlight colour of the theme |
| `r g y b m c` | red, green, yellow, blue, magenta, cyan | the theme's ANSI colours |
| `.` | none | only for a space |

Roles are single characters: `t d f a r g y b m c .`. A space has role `.`; every other cell has one of
the ten. Pieces for the Midnight theme avoid `b` and `c` (Midnight is neutral black, not blue).

### Fallbacks

When the pane is narrower than `columns`, load `fallback` instead, and repeat while it is still too wide.
A full piece falls back to a large or small piece of the same subject where one exists. A large piece may fall back
to a narrower large one (the pickup on Mars does), but a full one never to a full one. There is no
scaling: a piece is always shown at its own size, left aligned or centred as the start-screen layout says.

## Masters

A master is a large drawing of a picture, 150 to 170 columns by 40 to 48 rows, from which the app makes
other sizes and crops. Its id is the picture's name without `-small`, `-large` or `-full`, then `-master`
(`temple-master`, `ocean-wave-master`). It has the same `name` as the picture, its `fallback` is the widest
smaller drawing of it, its `size` is `full` and it does not move. The library list and its search leave masters
out. A master has more detail than the smaller drawings; it is not one of them blown up. They are in
`tools/scenes_masters.py`.

## Adding a piece

1. Pick a theme module in `tools/` (`scenes_midnight.py` and so on) and write a function
   `def my_scene(W, H) -> Layer`. Draw with the helpers in `lib.py` and `kit.py`: `Field` shapes converted by
   `.ascii()`, `.braille()`, `.quad()` or `.blocks()`, and direct `Layer.put/text/sprite/box` calls. Coordinates are
   columns across and half rows down (one row is 2 units), so circles come out round.
2. Register it under the function:
   `piece("id", "Name", "theme", "large", "line-drawing", ["line-drawing"], fallback="id-of-smaller", bg="dark")(my_scene)`
   For a piece that moves, take a third argument, `def my_scene(W, H, f)`, where `f` is the frame, and register it
   with `live(...)` as in `scenes_live.py`.
3. `python3 tools/build.py` writes `pieces/*.json` and `index.json`.
4. `python3 tools/validate.py` checks widths, characters, roles, size classes and fallbacks. It must print
   `0 errors`.
5. Look at it in the theme font: `node tools/sheet.mjs /tmp/sheet.png own <theme>` (needs the installed
   Playwright and JetBrains Mono). Redraw anything that does not read at once; drop it if it still does not.

Scene modules by kind: `scenes_live.py` and `scenes_live_more.py` (moving scenes), `scenes_lettering.py` and
`scenes_scenes.py` (ten animated lettering and scene subjects in a large and a small size each), `scenes_windmill.py`,
`scenes_liftoff.py` (with the NIGHT SHIFT headline) and `scenes_temple.py` (drawn cell by cell with `gridkit.py`),
`scenes_panorama.py` (the cabin at night, three sizes), `scenes_truck.py` (the pickup on the Mars base, two sizes) and
`scenes_newyear.py` (Fireworks and New Year over homes and a park, three sizes each).

A piece can also be written by hand as long as it passes `validate.py`: put the JSON in `pieces/` and add
its line to `index.json`. `build.py` overwrites both, so hand-made pieces belong in a scene module as a
sprite (`spr(r"""...""")`) rather than as a stray file.

## Rules the pieces follow

No solid filled pictures: shade and block characters are used for tone and edges, and a piece may not be
more than 6 percent full-block cells. Defaults stay calm and minimal; the larger scenes are choices in the
library. Everything is original, drawn by the generator from shapes and hand-made sprites; no existing
artwork, logo or character, and no network access.
