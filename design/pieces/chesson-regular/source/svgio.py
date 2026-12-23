"""Editable master SVGs for Chesson Regular, both ways.

export: masters.py -> one SVG per piece type. Each part is its own <path> inside <g id="parts">, drawn
        back to front; carved shadows (the knight's eye and nostril, drawn in the piece's shade colour)
        sit in <g id="carves">, and dark details (the bishop's slit) in <g id="details">. Part ids are the part names; an id
        starting with "acc-" marks an accent part (the knight's far ear). <g id="regions"> holds shading
        regions for a part carved from one piece (the pawn's ball and collar): ids
        "PART-1", "PART-2", ... back to front; they shape the shading only and never draw an outline.
        <g id="bands"> holds a drawn lit face for a part that shades as one solid although its outline is
        notched (the rook's turret): its id is the part name, and the part's shade band is the part minus it.
        <g id="guides"> holds the baseline,
        the piece's top line and the centre line, and is ignored on import.
import: master SVGs (as saved by Figma, Inkscape or Illustrator) -> the same P / DET structures that
        masters.py defines, so shade3.py can rebuild the shaded set from hand-edited files:
            python3 shade3.py --from-svg path/to/masters
        Paths may use any SVG path commands (relative, arcs, quadratics); transforms on a path or any
        ancestor group (matrix, translate, scale, rotate) are applied. The drawing must stay on the
        100 x 100 grid of the viewBox.
"""
import math, os, re, sys
import xml.etree.ElementTree as ET
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
from fontTools.svgLib.path import parse_path
from fontTools.pens.transformPen import TransformPen
from geom import B

NAMES = dict(K='king', Q='queen', R='rook', B='bishop', N='knight', P='pawn')
SVGNS = 'http://www.w3.org/2000/svg'

# ---------------------------------------------------------------- export
def export(outdir, P, DET, TOP, BASE, CARVE=None, SUB=None, BAND=None):
    CARVE, SUB, BAND = CARVE or {}, SUB or {}, BAND or {}
    os.makedirs(outdir, exist_ok=True)
    for t, name in NAMES.items():
        g = (f'<line x1="0" y1="{BASE}" x2="100" y2="{BASE}" stroke="#d24c3c" stroke-width=".25"/>'
             f'<line x1="0" y1="{TOP[t]}" x2="100" y2="{TOP[t]}" stroke="#3c78d2" stroke-width=".25" stroke-dasharray="1 1"/>'
             '<line x1="50" y1="0" x2="50" y2="100" stroke="#9aa3ad" stroke-width=".2"/>')
        parts = ''
        for n, b, role in P[t]:
            pid = f'acc-{n}' if role == 'acc' else n
            fill = '#ddd2c2' if role == 'acc' else '#f3eee4'
            parts += f'<path id="{pid}" d="{b.d()}" fill="{fill}" stroke="#2b211b" stroke-width=".4"/>'
        dets = ''.join(f'<path id="detail-{i + 1}" d="{b.d()}" fill="#2b211b"/>' for i, b in enumerate(DET.get(t, [])))
        carves = ''.join(f'<path id="carve-{i + 1}" d="{b.d()}" fill="#c8b69b"/>' for i, b in enumerate(CARVE.get(t, [])))
        regions = ''.join(f'<path id="{n}-{i + 1}" d="{b.d()}" fill="none" stroke="#3c78d2" stroke-width=".25" stroke-dasharray="1 .6"/>'
                          for n, rs in SUB.get(t, {}).items() for i, b in enumerate(rs))
        bands = ''.join(f'<path id="{n}" d="{b.d()}" fill="none" stroke="#2f9e6a" stroke-width=".25" stroke-dasharray=".6 .6"/>'
                        for n, b in BAND.get(t, {}).items())
        svg = (f'<svg xmlns="{SVGNS}" viewBox="0 0 100 100" width="600" height="600">'
               f'<title>Chesson Regular: {name} master</title>'
               f'<g id="guides">{g}</g><g id="parts">{parts}</g><g id="regions">{regions}</g><g id="bands">{bands}</g><g id="carves">{carves}</g><g id="details">{dets}</g></svg>\n')
        open(os.path.join(outdir, f'{name}.svg'), 'w').write(svg)

# ---------------------------------------------------------------- import
class _BPen:
    """fontTools pen -> B path (quadratics raised to cubics, open paths closed)."""
    def __init__(self): self.b = B(); self.cur = None; self.start = None
    def moveTo(self, p): self.b.M(*p); self.cur = self.start = p
    def lineTo(self, p): self.b.L(*p); self.cur = p
    def curveTo(self, *pts):
        if len(pts) == 3: self.b.C(*pts[0], *pts[1], *pts[2]); self.cur = pts[2]
        elif len(pts) == 2: self.qCurveTo(*pts)
        else: raise ValueError('curveTo with %d points' % len(pts))
    def qCurveTo(self, *pts):
        if len(pts) != 2: raise ValueError('implied on-curve quadratic runs are not supported')
        (cx, cy), (x, y) = pts; x0, y0 = self.cur
        self.b.C(x0 + 2 / 3 * (cx - x0), y0 + 2 / 3 * (cy - y0), x + 2 / 3 * (cx - x), y + 2 / 3 * (cy - y), x, y)
        self.cur = (x, y)
    def closePath(self): self.b.Z(); self.cur = self.start      # B.Z drops a redundant line back to the start
    def endPath(self): self.closePath()

def _matrix_mul(a, b):
    return (a[0] * b[0] + a[2] * b[1], a[1] * b[0] + a[3] * b[1], a[0] * b[2] + a[2] * b[3],
            a[1] * b[2] + a[3] * b[3], a[0] * b[4] + a[2] * b[5] + a[4], a[1] * b[4] + a[3] * b[5] + a[5])

def _matrix(s):
    """SVG transform attribute -> 6-tuple affine (a b c d e f)."""
    m = (1, 0, 0, 1, 0, 0)
    for fn, args in re.findall(r'(\w+)\s*\(([^)]*)\)', s or ''):
        v = [float(x) for x in re.split(r'[\s,]+', args.strip()) if x]
        if fn == 'matrix': t = tuple(v)
        elif fn == 'translate': t = (1, 0, 0, 1, v[0], v[1] if len(v) > 1 else 0)
        elif fn == 'scale': t = (v[0], 0, 0, v[1] if len(v) > 1 else v[0], 0, 0)
        elif fn == 'rotate':
            a = math.radians(v[0]); c, s_ = math.cos(a), math.sin(a)
            t = (c, s_, -s_, c, 0, 0)
            if len(v) == 3: t = _matrix_mul(_matrix_mul((1, 0, 0, 1, v[1], v[2]), t), (1, 0, 0, 1, -v[1], -v[2]))
        else: raise ValueError(f'unsupported transform {fn}')
        m = _matrix_mul(m, t)
    return m

def _tag(el): return el.tag.split('}')[-1]

def _walk(el, m, out):
    m2 = _matrix_mul(m, _matrix(el.get('transform')))
    if _tag(el) == 'path': out.append((el, m2))
    elif _tag(el) in ('rect', 'circle', 'ellipse', 'polygon', 'polyline', 'line'):
        raise ValueError(f'{_tag(el)} element "{el.get("id")}": convert shapes to paths before saving')
    for c in el: _walk(c, m2, out)

def _paths(root, gid):
    """(id, B) for every path inside the group with this id, in document (paint) order."""
    out = []
    def find(el, m):
        m2 = _matrix_mul(m, _matrix(el.get('transform')))
        if el.get('id') == gid:
            _walk_children(el, m2, out); return True
        return any(find(c, m2) for c in el)
    def _walk_children(el, m, acc):
        for c in el: _walk(c, m, acc)
    if not find(root, (1, 0, 0, 1, 0, 0)): return []
    res = []
    for el, m in out:
        pen = _BPen()
        parse_path(el.get('d', ''), TransformPen(pen, m) if m != (1, 0, 0, 1, 0, 0) else pen)
        res.append((el.get('id') or f'part{len(res) + 1}', pen.b))
    return res

def load(indir):
    P, DET, CARVE, SUB, BAND = {}, {}, {}, {}, {}
    for t, name in NAMES.items():
        f = os.path.join(indir, f'{name}.svg')
        root = ET.parse(f).getroot()
        vb = [float(x) for x in re.split(r'[\s,]+', root.get('viewBox', '').strip())]
        if vb != [0, 0, 100, 100]: raise ValueError(f'{f}: viewBox must be 0 0 100 100, found {vb}')
        parts = _paths(root, 'parts')
        if not parts: raise ValueError(f'{f}: no <g id="parts"> with paths')
        P[t] = [(pid[4:], b, 'acc') if pid.startswith('acc-') else (pid, b, '') for pid, b in parts]
        DET[t] = [b for _, b in _paths(root, 'details')]
        CARVE[t] = [b for _, b in _paths(root, 'carves')]
        for rid, b in _paths(root, 'regions'):
            part, _, n = rid.rpartition('-')
            if not part or not n.isdigit() or part not in {p for p, _, _ in P[t]}:
                raise ValueError(f'{f}: region "{rid}" must be named PART-N after a part in <g id="parts">')
            SUB.setdefault(t, {}).setdefault(part, []).append(b)
        for bid, b in _paths(root, 'bands'):
            if bid not in {p for p, _, _ in P[t]}:
                raise ValueError(f'{f}: band "{bid}" must be named after a part in <g id="parts">')
            BAND.setdefault(t, {})[bid] = b
    return P, DET, CARVE, SUB, BAND

# ---------------------------------------------------------------- standalone shaded files
SMALL_PX = 32   # squares up to this many CSS px take the small size

def standalone(symbols_svg, palette_css, outdir, pal='pp-ivory'):
    """One self-contained SVG per piece and side with the palette's colours written in. The cast shadow
    is left out: its tint depends on the square under the piece, so the board draws it (see sprite).
    A file holds both optical sizes. A media query in an SVG image asks for the width that the image is shown at, so every
    place that shows a piece gets the right one, and opened in a drawing program it is the regular size."""
    os.makedirs(outdir, exist_ok=True)
    rule = re.search(r'\.' + pal + r'\{([^}]*)\}', palette_css).group(1)
    vals = dict(re.findall(r'--([\w-]+):([^;]+)', rule))
    syms = dict(re.findall(r'<symbol id="pc-([KQRBNP](?:-s)?)" viewBox="0 0 100 100">(.*?)</symbol>', symbols_svg))
    for t in NAMES:
        body = f'<g class="regular">{syms[t]}</g><g class="small" display="none">{syms[t + "-s"]}</g>'
        for side, pre in (('white', 'w'), ('black', 'k')):
            col = {k: vals[f'{pre}-{k}'] for k in ('base', 'shade', 'hi', 'acc', 'acc2', 'ol')}
            s = re.sub(r'<path style="fill:var\(--cast\)"[^>]*/>', '', body)
            s = s.replace('var(--det,var(--ol))', col['ol'])
            s = re.sub(r'var\(--(base|shade|hi|acc2|acc|ol)\)', lambda m: col[m.group(1)], s)
            assert 'var(' not in s, (t, side)
            open(os.path.join(outdir, f'{side}-{NAMES[t]}.svg'), 'w').write(
                f'<svg xmlns="{SVGNS}" viewBox="0 0 100 100" width="100" height="100">'
                f'<style>@media (max-width:{SMALL_PX}px){{.regular{{display:none}}.small{{display:inline}}}}</style>{s}</svg>\n')
