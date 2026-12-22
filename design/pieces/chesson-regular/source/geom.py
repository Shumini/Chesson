"""Bezier path builder + pathops helpers for Chesson Regular v3 masters."""
import pathops
K = 0.5522847498  # cubic circle constant

class B:
    """Absolute-coordinate path: M, L, C, Z. Keeps exact cubic segments."""
    def __init__(self): self.cmd = []
    def M(self, x, y): self.cmd.append(('M', (x, y))); return self
    def L(self, x, y):
        if self.cmd and self.cmd[-1][0] != 'Z' and abs(self.cmd[-1][-1][0] - x) < 1e-6 and abs(self.cmd[-1][-1][1] - y) < 1e-6:
            return self            # skip zero-length lines (e.g. pills whose radius is half their height)
        self.cmd.append(('L', (x, y))); return self
    def C(self, a, b, c, d, x, y): self.cmd.append(('C', (a, b), (c, d), (x, y))); return self
    def Z(self):
        # a line straight back to the subpath's start is what Z draws anyway: drop it, so a path has one spelling
        start = next((c[1] for c in reversed(self.cmd) if c[0] == 'M'), None)
        if self.cmd and self.cmd[-1][0] == 'L' and start and all(abs(u - v) < 1e-6 for u, v in zip(self.cmd[-1][1], start)):
            self.cmd.pop()
        self.cmd.append(('Z',)); return self
    def add(self, other): self.cmd += other.cmd; return self
    def xmap(self, f):
        """New path with every x mapped through f (y unchanged): used for optical shifts and scaling."""
        n = B(); n.cmd = [(c[0],) + tuple((f(p[0]), p[1]) for p in c[1:]) for c in self.cmd]; return n
    def pmap(self, f):
        """New path with every point mapped through f(x, y): used to scale a group of parts together."""
        n = B(); n.cmd = [(c[0],) + tuple(f(*p) for p in c[1:]) for c in self.cmd]; return n
    def d(self):
        f = lambda p: '%g %g' % (round(p[0], 2), round(p[1], 2))
        out = []
        for c in self.cmd:
            if c[0] == 'Z': out.append('Z')
            else: out.append(c[0] + ' '.join(f(p) for p in c[1:]))
        return ''.join(out)
    def pp(self):
        p = pathops.Path()
        for c in self.cmd:
            if c[0] == 'M': p.moveTo(*c[1])
            elif c[0] == 'L': p.lineTo(*c[1])
            elif c[0] == 'C': p.cubicTo(*c[1], *c[2], *c[3])
            else: p.close()
        return p
    def nodes(self):
        """(on-curve points, handle lines) for construction overlays"""
        on, hd, cur = [], [], None
        for c in self.cmd:
            if c[0] in 'ML': cur = c[1]; on.append(cur)
            elif c[0] == 'C':
                hd.append((cur, c[1])); hd.append((c[3], c[2])); cur = c[3]; on.append(cur)
        return on, hd

def sym(top, segs, bottom, cx=50):
    """Symmetric closed shape. segs: right half from (cx,top) clockwise to (cx,bottom).
    Each seg: ('L',(x,y)) or ('C',(c1),(c2),(p)). Left half is mirrored."""
    b = B().M(cx, top)
    for s in segs:
        if s[0] == 'L': b.L(*s[1])
        else: b.C(*s[1], *s[2], *s[3])
    b.L(cx, bottom)
    # mirror: walk segments backwards, starting from the mirror of the last right-hand point
    pts = [(cx, top)]
    for s in segs: pts.append(s[-1])
    mir = lambda p: (2 * cx - p[0], p[1])
    b.L(*mir(pts[-1]))
    for i in range(len(segs) - 1, -1, -1):
        s = segs[i]; start = pts[i]
        if s[0] == 'L': b.L(*mir(start))
        else: b.C(*mir(s[2]), *mir(s[1]), *mir(start))
    return b.Z()

def rrect(x0, y0, x1, y1, r, rb=None):
    """rounded rectangle; r top corners, rb bottom corners"""
    rb = r if rb is None else rb
    b = B().M(x0 + r, y0).L(x1 - r, y0)
    b.C(x1 - r + r * K, y0, x1, y0 + r - r * K, x1, y0 + r)
    b.L(x1, y1 - rb)
    b.C(x1, y1 - rb + rb * K, x1 - rb + rb * K, y1, x1 - rb, y1)
    b.L(x0 + rb, y1)
    b.C(x0 + rb - rb * K, y1, x0, y1 - rb + rb * K, x0, y1 - rb)
    b.L(x0, y0 + r)
    b.C(x0, y0 + r - r * K, x0 + r - r * K, y0, x0 + r, y0)
    return b.Z()

def pill(x0, y0, x1, y1): return rrect(x0, y0, x1, y1, (y1 - y0) / 2)

def ellipse(cx, cy, rx, ry):
    b = B().M(cx, cy - ry)
    b.C(cx + rx * K, cy - ry, cx + rx, cy - ry * K, cx + rx, cy)
    b.C(cx + rx, cy + ry * K, cx + rx * K, cy + ry, cx, cy + ry)
    b.C(cx - rx * K, cy + ry, cx - rx, cy + ry * K, cx - rx, cy)
    b.C(cx - rx, cy - ry * K, cx - rx * K, cy - ry, cx, cy - ry)
    return b.Z()

def circle(cx, cy, r): return ellipse(cx, cy, r, r)

def lens(x0, y0, x1, y1, w):
    """pointed leaf shape from p0 to p1, max width w"""
    import math
    dx, dy = x1 - x0, y1 - y0; L_ = math.hypot(dx, dy); nx, ny = -dy / L_, dx / L_
    k = w * 0.66
    a1 = (x0 + dx * .3 + nx * k, y0 + dy * .3 + ny * k); a2 = (x0 + dx * .7 + nx * k, y0 + dy * .7 + ny * k)
    b1 = (x0 + dx * .7 - nx * k, y0 + dy * .7 - ny * k); b2 = (x0 + dx * .3 - nx * k, y0 + dy * .3 - ny * k)
    return B().M(x0, y0).C(*a1, *a2, x1, y1).C(*b1, *b2, x0, y0).Z()

# ---------- pathops helpers
def U(paths):
    out = pathops.Path()
    pathops.union(paths, out.getPen()) if False else None
    return pathops.union(paths) if hasattr(pathops, 'union') else None

def union(paths):
    b = pathops.OpBuilder(fix_winding=True)
    for p in paths: b.add(p, pathops.PathOp.UNION)
    return b.resolve()
def diff(a, b): return pathops.op(a, b, pathops.PathOp.DIFFERENCE, fix_winding=True)
def inter(a, b): return pathops.op(a, b, pathops.PathOp.INTERSECTION, fix_winding=True)
def T(p, dx, dy): return p.transform(1, 0, 0, 1, dx, dy)
def band(p, w):
    q = pathops.Path(p); q.stroke(w, pathops.LineCap.ROUND_CAP, pathops.LineJoin.ROUND_JOIN, 4)
    q.convertConicsToQuads(0.005)
    return q
def dilate(p, r): return union([p, band(p, 2 * r)])
def erode(p, r): return diff(p, band(p, 2 * r))
def opening(p, r): return dilate(erode(p, r), r)
def closing(p, r): return erode(dilate(p, r), r)
def empty(p): return len(list(p.segments)) == 0 or abs(p.area) < 0.3

def drop_small(p, a):
    """p without the filled pieces smaller than a square units (holes are kept)."""
    out = pathops.Path(); pen = out.getPen()
    for c in p.contours:
        q = pathops.Path(); c.draw(q.getPen())
        if abs(q.area) < a and abs(inter(q, p).area) > .5 * abs(q.area): continue
        c.draw(pen)
    return out

class _ToB:
    """pathops/fontTools pen -> B (lines and cubics; Skia path ops keep cubics as cubics)."""
    def __init__(self): self.b = B()
    def moveTo(self, p): self.b.M(*p)
    def lineTo(self, p): self.b.L(*p)
    def curveTo(self, *pts):
        if len(pts) != 3: raise ValueError('only cubic segments are expected')
        self.b.C(*pts[0], *pts[1], *pts[2])
    def qCurveTo(self, *pts): raise ValueError('quadratic segment from a boolean op')
    def closePath(self): self.b.Z()
    def endPath(self): self.b.Z()
def to_B(p):
    """A pathops path as a B path, so a boolean result can be stored and exported like a hand-drawn outline."""
    pen = _ToB(); p.draw(pen); return pen.b

def dpath(p, nd=2):
    f = lambda q: '%g %g' % (round(q[0], nd), round(q[1], nd))
    out = []
    for verb, pts in p:
        v = verb.name
        if v == 'MOVE': out.append('M' + f(pts[0]))
        elif v == 'LINE': out.append('L' + f(pts[0]))
        elif v == 'QUAD': out.append('Q' + ' '.join(f(q) for q in pts))
        elif v == 'CUBIC': out.append('C' + ' '.join(f(q) for q in pts))
        elif v == 'CLOSE': out.append('Z')
        else: raise ValueError(v)
    return ''.join(out)
