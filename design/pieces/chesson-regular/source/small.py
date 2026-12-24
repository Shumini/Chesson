"""The small optical size of Chesson Regular, for squares of 32 px and less (FR-UI-05) -> SVG <symbol>s.
It is drawn from the same masters as the regular size (shade3.py), so an edited outline reaches both. What can't be read
at that size goes, and what tells the pieces apart grows:
- one outline round the whole piece, 1.8 times as heavy, and no line, shadow or accent part inside it;
- one shade band and one highlight for the whole piece, without small bits, and no cast shadow;
- the queen has three points with larger pearls instead of five, and the king's cross has longer arms;
- the bishop's slit and the knight's eye are larger, in the outline's colour, and the nostril goes.
The file of a piece holds both sizes, and picks one by the width it is shown at (see standalone() in svgio.py)."""
import os, sys; HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
from masters import P, DET, CARVE
from geom import sym, union, diff, inter, T, dilate, erode, opening, closing, dpath, drop_small

OUT = 2.7              # outline (units of a 100-unit square): 0.65 px at 24 px per square
WEIGHT = (0.50, 0.60)  # extra outline toward the shadow side (down-right)
SHADE = (9.0, 2.4)     # shift of the one shade band
LIGHT = (7.0, 2.0)     # shift of the one highlight
MIN_HL = 20            # highlight pieces smaller than this (square units) are dropped
GONE = {('Q', 'p1'), ('Q', 'p2')}   # the pearls between the three points that stay


def crown():
    """The queen's crown with three points. Its flanks, and the tips under the pearls, are the regular crown's."""
    return sym(14.0, [('C', (51.6, 19.0), (55.0, 26.5), (60.0, 28.6)),     # centre tip -> valley
                      ('C', (64.4, 27.4), (68.6, 24.6), (70.8, 21.0)),     # up to the outer tip
                      ('C', (69.0, 30.0), (64.0, 40.0), (62.6, 48.6))], 48.6)


def scaled(b, kx, ky, cx, cy):
    return b.pmap(lambda x, y: (cx + (x - cx) * kx, cy + (y - cy) * ky))


def drawn(t, name, b):
    """A part of piece type t as the small size draws it."""
    x0, y0, x1, y1 = b.pp().bounds
    if (t, name) == ('Q', 'crown'): return crown()
    if t == 'Q' and name in ('p0', 'p3', 'p4'): return scaled(b, 1.25, 1.25, (x0 + x1) / 2, (y0 + y1) / 2)
    if (t, name) == ('K', 'cross'): return scaled(b, 1.35, 1.12, 50, y1)
    return b


def build(t):
    piece = closing(union([drawn(t, n, b).pp() for n, b, _ in P[t] if (t, n) not in GONE]), 0.6)
    edge = dilate(piece, OUT)
    solid = closing(piece, 5.0)     # without the gaps in crown and turret, so that only the outer edges take shade and light
    shade = opening(inter(diff(solid, T(solid, -SHADE[0], -SHADE[1])), piece), 0.8)
    light = inter(diff(solid, T(solid, *LIGHT)), erode(piece, 1.2))
    light = drop_small(opening(diff(light, dilate(shade, 1.0)), 1.3), MIN_HL)
    marks = [dilate(b.pp(), 0.9) for b in DET.get(t, [])] + [dilate(b.pp(), 0.5) for b in CARVE.get(t, [])[:1]]
    layers = [('ol', union([edge, T(edge, *WEIGHT)])), ('base', piece), ('shade', shade), ('hi', light)] + [('ol', m) for m in marks]
    return (f'<symbol id="pc-{t}-s" viewBox="0 0 100 100">'
            + ''.join(f'<path style="fill:var(--{colour})" d="{dpath(shape)}"/>' for colour, shape in layers) + '</symbol>')
