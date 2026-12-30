"""Small pieces of a few strokes, for a quiet start screen."""
from build import piece
from lib import Layer


def drawn(rows, roles):
    def scene(W, H):
        L = Layer(W, H)
        L.sprite(0, 0, rows, "t", roles)
        return L
    return scene


def minimal(id, name, note, rows, roles):
    width = max(map(len, rows))
    piece(id, name, "neutral", "small", "line-drawing", bg="any", dims=(width, len(rows)),
          note="Minimal. " + note)(drawn(rows, roles))


minimal("minimal-cup", "Cup of tea", "A warm cup.",
        ["   ) ) )",
         "  ( ( (",
         " ┌───────┐",
         " │       ├╮",
         " │       ├╯",
         " ╰───────╯"],
        ["   d d d",
         "  d d d",
         " ttttttt t",
         " t       tt",
         " t       tt",
         " ttttttttt"])
minimal("minimal-boat", "Paper boat", "A folded boat on two lines of water.",
        ["      ╱╲",
         "     ╱  ╲",
         " ╲‾‾╱‾‾‾‾╲‾‾╱",
         "  ╲________╱",
         "~  ~~~  ~~  ~~"],
        ["      tt",
         "     t  t",
         " tttttttttttt",
         "  tttttttttt",
         "a  aaa  aa  aa"])
minimal("minimal-peaks", "Two peaks", "Two mountains and a sun.",
        ["              o",
         "      /\\",
         "     /  \\  /\\",
         "    /    \\/  \\",
         "___/      \\   \\___"],
        ["              a",
         "      tt",
         "     t  t  dd",
         "    t    td  d",
         "dddt      t   dddd"])
