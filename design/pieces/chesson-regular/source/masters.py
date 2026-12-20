"""Chesson Regular masters (final set, thirteenth issue): every part is a hand-placed cubic Bezier outline.
Grid: 100 x 100 square, x centre 50, shared baseline y = 88.5 (bottom of every base)."""
import os, sys; HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
from geom import B, sym, rrect, pill, ellipse, circle, lens, union, to_B

BASE = 88.5
DRAW_TOP = {'P': 25.0, 'R': 20.0, 'N': 12.6, 'B': 11.8, 'Q': 9.4, 'K': 5.6}   # tops the drawings were made at
LIFT = {'P': 3.0, 'R': 5.6, 'N': 2.2, 'B': 1.8, 'Q': 0.0, 'K': -2.0}   # how far each head is raised to even the heights
P_SCALE, R_SCALE = 1.10, 1.05                                          # pawn head and rook turret grow a little as they rise
FP = 26.5                                                              # pawn foot half-width
def lifted(parts, dy, k=1.0, cy=0.0):   # scale parts by k about (50, cy), then raise them by dy
    return [(n, b.pmap(lambda x, y: (50 + (x - 50) * k, cy + (y - cy) * k - dy)), r) for n, b, r in parts]

# ---------------- one proportion system for every piece, taken from the approved pawn (sixth issue)
# basement: the body turns from concave to convex on the line INF_Y, swells out by HIP into round hips that
# land upright on LAND_Y, then steps out 1.4 onto a foot band down to the baseline. Same heights for every piece.
# head : body = HEAD_SHARE : 1 - HEAD_SHARE above the basement, measured at the bottom of the collar.
INF_Y, LAND_Y, HIP, STEP = 73.5, 81.6, 6.0, 1.4
HEAD_SHARE = (55.8 - 25.0) / (INF_Y - 25.0)          # the pawn's: head 30.8 of 48.5 = 0.635
def foot(F):                       # foot band of half-width F
    return rrect(50 - F, LAND_Y, 50 + F, BASE, 1.2, 2.6)
def bell(top, n, yneck, F):
    """Body from a hidden top at y=top: straight neck of half-width n down to yneck, a concave flare to the
    inflection on INF_Y, convex hips landing upright at half-width F - STEP. The flare's first handle sits where
    the neck line meets the shared inflection tangent (slope 2.59/3.56), so every piece passes the turn with
    zero curvature, whatever its width. The pawn's own bell is bell(54.2, 7.4, 56.7, 25.0)."""
    L = F - STEP; xi = 50 + L - HIP; t = (xi - 50 - n) / 10.2
    return sym(top, [('L', (50 + n, top)), ('L', (50 + n, yneck)),
                     ('C', (50 + n, INF_Y - 0.7275 * (xi - 50 - n)), (xi - 3.56 * t, INF_Y - 2.59 * t), (xi, INF_Y)),
                     ('C', (xi + 2.02, INF_Y + 1.47), (50 + L, 77.86), (50 + L, LAND_Y)),
                     ('L', (50 + L, LAND_Y + 2.4))], LAND_Y + 2.4)
def scale_about(parts, k, cy):     # scale parts about (50, cy), the piece's top
    return [(n, b.pmap(lambda x, y: (50 + (x - 50) * k, cy + (y - cy) * k)), r) for n, b, r in parts]

P = {}
# ---------------- PAWN: big round head, cushion collar, short neck, bell body (concave flare into convex hips) on a foot band
def flange(y0, y1, hw, hb):     # cushion collar: flat top, rounded wings, underside tucked in toward the neck
    return sym(y0, [('L', (50 + hw - 2.2, y0)), ('C', (50 + hw - 0.6, y0), (50 + hw, y0 + 1.0), (50 + hw, y0 + 2.6)),
                    ('C', (50 + hw, y0 + 5.0), (50 + hb + 3.2, y1), (50 + hb, y1))], y1)
def pawn_head(cy=37.6, r=12.6, y0=47.6, y1=55.8, hw=16.2, hb=10.4, f=1.2):
    """Ball and cushion collar turned from one piece: the ball runs down past its equator into a small
    concave fillet of radius f, which turns out onto the flat top of the collar. One outline, no seam."""
    from math import atan2, cos, sin, tan, pi
    fy = y0 - f; fx = 50 + ((r + f) ** 2 - (fy - cy) ** 2) ** .5           # fillet centre, tangent to ball and collar top
    a = atan2(fy - cy, fx - 50)                                             # ball angle (below the equator) at the tangent
    tb = (50 + r * cos(a), cy + r * sin(a))                                 # tangent point on the ball
    k = .5523 * r; h = 4 / 3 * tan(a / 4) * r
    segs = [('C', (50 + k, cy - r), (50 + r, cy - k), (50 + r, cy)),       # quarter of the ball
            ('C', (50 + r, cy + h), (tb[0] + h * sin(a), tb[1] - h * cos(a)), tb)]   # on past the equator
    # fillet: from the ball tangent, around the fillet centre, to straight below it on the collar top
    p0 = pi + a; p1 = pi / 2; n = 2; step = (p1 - p0) / n; hf = 4 / 3 * tan(abs(step) / 4) * f
    for i in range(n):
        q0, q1 = p0 + i * step, p0 + (i + 1) * step
        P0 = (fx + f * cos(q0), fy + f * sin(q0)); P1 = (fx + f * cos(q1), fy + f * sin(q1))
        sg = -1 if step < 0 else 1
        segs.append(('C', (P0[0] - sg * hf * sin(q0), P0[1] + sg * hf * cos(q0)),
                          (P1[0] + sg * hf * sin(q1), P1[1] - sg * hf * cos(q1)), P1))
    segs += [('L', (50 + hw - 2.2, y0)), ('C', (50 + hw - 0.6, y0), (50 + hw, y0 + 1.0), (50 + hw, y0 + 2.6)),
             ('C', (50 + hw, y0 + 5.0), (50 + hb + 3.2, y1), (50 + hb, y1))]
    return sym(cy - r, segs, y1)
P['P'] = [
    ('body', bell(54.2 - LIFT['P'], 7.4 * P_SCALE, 56.7 - LIFT['P'], FP), ''),   # the canon: neck, concave flare, inflection, hips
] + lifted([
    ('head', pawn_head(), ''),                                                    # ball and collar, one turned part
], LIFT['P'], P_SCALE, 55.8) + [
    ('base', foot(FP), ''),
]
# A part turned from one piece keeps one outline but is shaded as the solids it is made of (SUB, back to
# front): each solid takes the locked shade band and highlights of its own size, where no solid in front
# covers it. The pawn's collar stands in front of the ball, so its lit top edge runs straight under the
# ball: the joint reads from light and the outline's fillet, never from a drawn line.
SUB = {'P': {'head': [b for _, b, _ in lifted([('ball', circle(50, 37.6, 12.6), ''),
                                               ('collar', flange(47.6, 55.8, 16.2, 10.4), '')], LIFT['P'], P_SCALE, 55.8)]}}
# ---------------- ROOK: tapered tower, corbel band, crenellated top
def rook_turret(f=1.0):
    """The turret carved from one block: three merlons rise from it with no seam, their crenel floors meeting
    the merlon sides in concave fillets of radius f. Merlon corners keep their approved radii: 2.4 on the
    outer merlons, 1.4 on the middle one; the block's lower corners are 2.4."""
    y0, nd, y1, k = DRAW_TOP['R'], 27.8, 37.2, .5523
    merlons = ((29.0, 38.4, 2.4), (45.4, 54.6, 1.4), (61.6, 71.0, 2.4))
    b = B().M(29.0 + 2.4, y0)
    for i, (a, c, r) in enumerate(merlons):
        if i: b.L(a, y0 + r).C(a, y0 + r - k * r, a + r - k * r, y0, a + r, y0)        # up the merlon's left side
        b.L(c - r, y0).C(c - r + k * r, y0, c, y0 + r - k * r, c, y0 + r)              # across its top
        if i < 2:                                                                       # down into the crenel
            n = merlons[i + 1][0]
            b.L(c, nd - f).C(c, nd - f + k * f, c + f - k * f, nd, c + f, nd)
            b.L(n - f, nd).C(n - f + k * f, nd, n, nd - f + k * f, n, nd - f)
    r = 2.4
    b.L(71.0, y1 - r).C(71.0, y1 - r + k * r, 71.0 - r + k * r, y1, 71.0 - r, y1)
    b.L(29.0 + r, y1).C(29.0 + r - k * r, y1, 29.0, y1 - r + k * r, 29.0, y1 - r)
    b.L(29.0, y0 + r).C(29.0, y0 + r - k * r, 29.0 + r - k * r, y0, 29.0 + r, y0)
    return b.Z()
P['R'] = [
    ('body', bell(41.0 - LIFT['R'], 14.2 * R_SCALE, 43.5 - LIFT['R'], 29.0), ''),   # tower walls into the shared hips
] + lifted([
    ('band', pill(31.6, 36.0, 68.4, 42.6), ''),
    ('top', rook_turret(), ''),                                                   # merlons and block, one carved part
], LIFT['R'], R_SCALE, 42.6) + [
    ('base', foot(29.0), ''),
]
# BAND: a part that shades as one solid although its outline is notched. Its shade band is the part minus this lit
# face. The rook's turret is round, like the tower under it, so it shades as one block, not merlon by merlon: the lit
# face is the turret filled in to a plain block, moved left until its right edge sits on the right merlon's left edge
# (so that merlon lies wholly in shade) and up by the usual 10% of its height.
def lit_face(fill, edge):
    x0, y0, x1, y1 = fill.pp().bounds
    return fill.pmap(lambda x, y: (x - (x1 - edge), y - min(max(.10 * (y1 - y0), 1.0), 3.2)))
BAND = {'R': {'top': lit_face(lifted([('fill', rrect(29.0, DRAW_TOP['R'], 71.0, 37.2, 2.4, 2.4), '')], LIFT['R'], R_SCALE, 42.6)[0][1],
                              50 + (61.6 - 50) * R_SCALE)}}
# ---------------- BISHOP: ball, pointed mitre with slit, collar, slender flared stem
# bishop: the approved mitre, scaled 0.94 about the top so the collar comes within 2 units of the pawn's ratio
# (a full match, collar bottom at 51.0, would shrink the mitre by a fifth); the ball keeps its size
BCB = 57.6                                          # collar bottom
KB = (BCB - DRAW_TOP['B'] + LIFT['B']) / (60.6 - DRAW_TOP['B'])   # mitre scale
_bs = lambda x, y: (50 + (x - 50) * KB, DRAW_TOP['B'] - LIFT['B'] + (y - DRAW_TOP['B']) * KB)
P['B'] = [
    ('stem', bell(BCB - 3.6, 6.6, BCB + 0.9, 26.8), ''),
    ('mitre', sym(19.4, [('C', (56.0, 23.6), (66.2, 30.4), (66.4, 40.6)),
                         ('C', (66.6, 48.6), (61.8, 54.2), (57.0, 57.4))], 57.4).pmap(_bs), ''),
    ('collar', pill(35.0, BCB - 5.8 * KB, 65.0, BCB), ''),                       # collar keeps its full width
    ('ball', circle(50, 16.1 - LIFT['B'], 4.3), ''),
    ('base', foot(26.8), ''),
]
DET = {'B': [lens(58.8, 29.2, 47.2, 44.2, 2.6).pmap(_bs)]}
# ---------------- QUEEN: five-point coronet flaring from the collar; tips sit inside the pearls
def stem():                                          # king and queen (sixth issue): stem, collar, ring and slab base
    return sym(50.0, [('L', (57.8, 50.0)),
                      ('C', (58.2, 62.0), (61.4, 72.6), (69.4, 76.4)),
                      ('L', (69.2, 78.5))], 78.5)
def base(x0, x1, top=80.6):       # king and queen slab, softer top corners than bottom
    return rrect(x0, top, x1, BASE, 3.4, 2.6)
def ring(x0, x1, y0=75.8, y1=81.2):  # king and queen fillet ring between slab and stem
    return pill(x0, y0, x1, y1)
def queen_crown():
    return sym(15.6, [
        ('C', (51.0, 19.0), (52.8, 23.0), (55.0, 24.6)),      # centre tip -> first valley
        ('C', (57.2, 23.4), (59.4, 21.0), (60.4, 17.6)),      # up to inner tip
        ('C', (61.0, 21.0), (62.4, 24.2), (64.0, 25.6)),      # down to outer valley
        ('C', (66.4, 24.8), (68.8, 23.4), (70.8, 21.0)),      # up to outer tip
        ('C', (69.0, 30.0), (64.0, 40.0), (62.6, 48.6)),      # outer flank, concave, into the collar
    ], 48.6)
P['Q'] = [
    ('stem', stem(), ''),
    ('crown', queen_crown(), ''),
    ('collar', pill(33.4, 46.4, 66.6, 52.4), ''),
    ('p0', circle(50, 12.8, 3.4), ''), ('p1', circle(60.5, 15.2, 3.0), ''), ('p2', circle(39.5, 15.2, 3.0), ''),
    ('p3', circle(71.1, 18.6, 2.8), ''), ('p4', circle(28.9, 18.6, 2.8), ''),
    ('ring', ring(23.6, 76.4), ''),
    ('base', base(19.4, 80.6), ''),
]
# ---------------- KING: cross pattee, dome, crown flaring from the collar to a crisp flat top
def cross():
    # a gently flared cross; the gap between the arms and the dome stays open at 32 px
    return sym(DRAW_TOP['K'], [
        ('L', (52.8, DRAW_TOP['K'])),
        ('C', (52.3, 6.8), (52.2, 8.0), (52.2, 9.4)),         # top arm
        ('C', (54.0, 9.4), (55.8, 9.2), (57.6, 8.8)),         # right arm, upper side
        ('L', (57.6, 14.2)),
        ('C', (55.8, 13.8), (54.0, 13.6), (52.2, 13.6)),      # right arm, lower side
        ('C', (52.2, 15.4), (52.3, 17.6), (52.6, 20.2)),      # foot, into the dome
    ], 20.2)
P['K'] = [    # sixth-issue king; its head sits 2.0 lower on the same stem, compressed above the ring, to even out the ladder
    ('stem', stem().pmap(lambda x, y: (x, y if y >= 76.4 else 76.4 - (76.4 - y) * (76.4 - 50.0 + LIFT['K']) / (76.4 - 50.0))), ''),
] + lifted([
    ('cross', cross(), ''),
    ('dome', sym(18.4, [('C', (57.0, 18.4), (61.8, 21.4), (62.2, 26.0))], 26.0), ''),
    ('crown', sym(24.4, [('L', (67.4, 24.4)), ('C', (68.6, 24.4), (69.4, 25.0), (69.4, 26.2)),
                         ('C', (66.0, 33.0), (62.6, 41.6), (62.6, 49.8))], 49.8), ''),
    ('collar', pill(33.4, 46.4, 66.6, 52.4), ''),
], LIFT['K']) + [
    ('ring', ring(23.6, 76.4), ''),
    ('base', base(19.4, 80.6), ''),
]
# ---------------- KNIGHT: a horse's head built on the classic construction: a cheek circle (the jowl) and a
# smaller muzzle circle on a head axis tilted about 37 degrees, joined by a straight forehead-and-nose line above
# and the jaw line below. The eye sits a third of the way from poll to nose, just under the top line, at the
# top front of the cheek circle. The mouth is closed; the throatlatch sits behind the jowl, so the neck is slim.
def knight_head():
    b = B().M(62.0, 78.5)
    b.C(64.6, 66.0, 64.4, 52.0, 61.0, 41.6)        # back of the neck (under the mane)
    b.C(59.6, 36.8, 58.0, 31.6, 56.6, 27.4)        # up to the back of the ear
    b.C(56.6, 22.0, 54.8, 16.6, 51.8, DRAW_TOP['N'])  # back of the ear to its tip
    b.C(50.4, 16.0, 49.4, 20.4, 49.0, 25.0)        # front of the ear, down to its base
    b.C(46.6, 26.2, 43.6, 28.2, 40.6, 30.4)        # forehead, over the brow
    b.C(34.6, 34.8, 27.6, 40.4, 22.4, 45.2)        # straight nasal line
    b.C(20.0, 47.4, 18.4, 50.4, 18.6, 53.0)        # nose rounding into the muzzle
    b.C(18.7, 54.2, 19.3, 55.0, 20.4, 55.4)        # upper lip
    b.L(22.6, 56.0)                                # closed mouth: a small notch only
    b.L(22.2, 56.8)
    b.C(22.0, 58.4, 23.2, 60.2, 25.4, 60.2)        # lower lip, set back under the upper, and chin
    b.C(26.6, 60.2, 27.8, 59.6, 29.4, 59.4)        # chin groove
    b.C(33.0, 58.4, 36.2, 56.2, 39.2, 55.4)        # jaw line, rising to the vascular notch
    b.C(41.8, 55.0, 43.8, 57.2, 46.8, 57.3)        # the jowl drops just behind the notch
    b.C(50.4, 57.4, 53.6, 54.6, 54.6, 51.0)        # and rounds up to the throatlatch
    b.C(54.2, 57.0, 51.0, 62.4, 46.2, 66.4)        # underside of the neck
    b.C(41.6, 70.2, 37.6, 73.6, 36.4, 78.5)        # chest, down behind the ring
    return b.Z()
def knight_skirt():                                # the shared hips under the neck, with a rounded top ledge
    L = 28.4 - STEP; xi = 50 + L - HIP
    return sym(72.4, [('L', (xi - 3.4, 72.4)), ('C', (xi - 1.51, 72.4), (xi - 0.75, 72.95), (xi, INF_Y)),
                      ('C', (xi + 2.02, INF_Y + 1.47), (50 + L, 77.86), (50 + L, LAND_Y)), ('L', (50 + L, LAND_Y + 2.4))], LAND_Y + 2.4)
def knight_ear2():                                  # far ear, seen just behind the near one
    return B().M(52.3, 24.4).C(53.8, 20.6, 55.55, 17.0, 57.4, 14.2).C(58.79, 17.4, 59.61, 20.8, 59.3, 24.6).Z()
def knight_mane():                                  # three broad locks that flick back and down
    b = B().M(55.2, 23.8)
    b.C(60.0, 21.8, 65.6, 23.8, 67.6, 30.6).C(66.5, 30.8, 65.6, 31.6, 65.0, 33.0)   # lock 1
    b.C(70.4, 35.6, 73.6, 41.0, 73.6, 48.4).C(72.4, 48.2, 71.4, 48.8, 70.7, 50.2)   # lock 2
    b.C(74.0, 55.0, 75.0, 60.8, 73.4, 66.6).C(72.4, 66.6, 71.6, 67.2, 70.9, 68.2)   # lock 3, tip clear of the skirt
    b.C(70.1, 72.0, 69.4, 75.6, 68.5, 78.5)
    b.L(56.0, 78.5).L(57.0, 55.0).L(53.0, 36.0).L(50.8, 26.0)                        # inner edge, under the head
    return b.Z()
def knight_neck():                                  # head, neck and mane carved from one piece: one outline
    return to_B(union([knight_head().pp(), knight_mane().pp()]))
P['N'] = lifted([
    ('ear2', knight_ear2(), 'acc'),
    ('head', knight_neck(), ''),
], LIFT['N']) + [
    ('skirt', knight_skirt(), ''),
    ('base', foot(28.4), ''),
]
# Head, neck and mane are one carved part with no line between them, and it is shaded as one solid: one band
# along the back edge, so the mane's locks read from the band's scalloped edge and no shadow runs between head and mane.
# Carved shadows: drawn in the piece's own shade colour, no outline. The knight has no eyeball.
CARVE = {'N': [
    B().M(39.8, 37.3).C(40.6, 34.5, 43.4, 32.7, 46.4, 32.9).C(45.8, 35.7, 43.0, 37.7, 39.8, 37.3).Z(),     # eye socket
    B().M(22.0, 51.6).C(21.4, 49.6, 22.8, 47.8, 25.8, 46.8).C(25.2, 48.8, 24.6, 50.6, 23.6, 51.8)
       .C(23.0, 52.4, 22.2, 52.2, 22.0, 51.6).Z(),                                                        # nostril
]}
CARVE['N'] = [b.pmap(lambda x, y: (x, y - LIFT['N'])) for b in CARVE['N']]
TOP = {t: round(min(b.pp().bounds[1] for _, b, _ in P[t]), 2) for t in P}       # the height ladder, as drawn
