"""Apply the Chesson Regular shading to the Bezier masters -> SVG <symbol>s.
Every part, white or black, gets the same three layers: a flat base, one shade band (offset
clamp(.27w,2.6,9.5) x clamp(.10h,1,3.2)) and one highlight (offset 3.0/2.8, inset 1.0, opened by 0.75).
A highlight stops 0.7 short of the shade band and the carved shadows; hairlines left beside a part in front and pieces
under 1.5 square units are dropped. Accent parts (the knight's far ear) take none. Cast shadow = closed silhouette
offset 4.6/3.6 (lifted 8.5/10.5), opened by 0.5. Weighted outer contour and finer inner lines."""
import os, sys; HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
import importlib
import masters; importlib.reload(masters)
from masters import P, DET, CARVE, SUB, BAND
from geom import union, diff, inter, T, dilate, erode, opening, closing, dpath, empty, drop_small

OUT = 1.5             # outer contour, light side (units of a 100-unit square)
WEIGHT = (0.40, 0.50) # extra contour weight toward the shadow side (down-right)
INNER = 1.7           # inner line stroke; half of it shows
GAP = 0.7             # a highlight stops this far short of the shade band, so light never touches shadow
MIN_HL = 1.5          # highlight pieces smaller than this (square units) read as specks and are dropped
SH, SH_LIFT, CLOSE = (4.6, 3.6), (8.5, 10.5), 2.6
# parts, or regions of a part (numbered from 1, back to front), whose shade band takes its own shift
SHIFT = {('N', 'head', None): (9.5, 0.0),   # the knight's head, neck and mane: the full 9.5 of the other large parts, sideways
                                            # only, so the band runs only down the back edge
         ('K', 'cross', None): (1.8, 1.0)}   # sized from the upright (0.4 x 4.4), not the whole cross, so the band doesn't swallow it

def build(t, lift=False, sid=None):
    parts = [(n, b.pp(), r, b) for n, b, r in P[t]]
    sil = union([p for _, p, _, _ in parts])
    c0 = dilate(sil, OUT)
    contour = union([c0, T(c0, *WEIGHT)])
    sh = SH_LIFT if lift else SH
    cast = diff(T(closing(contour, CLOSE), *sh), contour)
    cast = opening(cast, 0.5)
    out = [f'<path style="fill:var(--cast)" d="{dpath(cast)}"/>',
           f'<path style="fill:var(--ol)" d="{dpath(contour)}"/>']
    def shading(g, name, role, extra=None, ri=None):
        """The shade band and highlight of one solid: (shade, hl) as paths. `extra` is outline
        next to the solid that its own shape doesn't reach (the pawn's fillets): it takes the side of the
        band only, so the fillet on the shadow side is shaded and the one on the lit side stays lit."""
        x0, y0, x1, y1 = g.bounds; w, h = x1 - x0, y1 - y0
        sx = min(max(0.27 * w, 2.6), 9.5); sy = min(max(0.10 * h, 1.0), 3.2)
        if (t, name, ri) in SHIFT: sx, sy = SHIFT[t, name, ri]
        # the queen's spiky crown takes its band from its filled-in outline, so only the outer right edge is shaded
        src = closing(g, 6.0) if name == 'crown' else g
        inner = erode(g, 1.0)
        if name in BAND.get(t, {}): band = diff(g, BAND[t][name].pp())   # a drawn lit face (the rook's turret, see masters.py)
        else: band = diff(g, T(src, -sx, -sy))
        if extra is not None: band = union([band, diff(extra, T(src, -sx, 0))])
        return band, opening(inter(diff(g, T(g, 3.0, 2.8)), inner), 0.75)
    carves = [b.pp() for b in CARVE.get(t, [])]
    for i, (name, g, role, b) in enumerate(parts):
        Bv, Sv = ('--acc', '--acc2') if role == 'acc' else ('--base', '--shade')
        out.append(f'<path style="fill:var({Bv});stroke:var(--ol);stroke-width:{INNER};paint-order:stroke;stroke-linejoin:round" d="{b.d()}"/>')
        regs = SUB.get(t, {}).get(name)
        if not regs:
            shade, hl = shading(g, name, role)
        else:
            # one outline, shaded as the solids it is turned from, back to front (see SUB in masters.py):
            # each solid shows its own shade band and highlights where no solid in front covers it
            # a region already inside the outline is used as drawn (clipping it would only add rounding noise)
            regs = [rp if abs(diff(rp, g).area) < 1e-6 else inter(rp, g) for rp in (r.pp() for r in regs)]
            rest = diff(g, union(regs))      # outline no solid claims (the pawn's fillets) goes to the solid at the back
            rest = None if empty(rest) else rest
            acc = [[], []]
            for j, rg in enumerate(regs):
                ext = union([rg, rest]) if j == 0 and rest is not None else rg
                rvis = diff(ext, union(regs[j + 1:])) if j + 1 < len(regs) else ext
                for k, layer in enumerate(shading(rg, name, role, rest if j == 0 else None, j + 1)): acc[k].append(inter(layer, rvis))
            shade, hl = (union(a) for a in acc)
        # no light line in or against a shadow area: the highlight stops GAP short of the band and of the carved
        # shadows (the knight's eye and nostril), with round ends
        dark = [x for x in [shade] + carves if not empty(x)]
        if dark: hl = opening(diff(hl, dilate(union(dark), GAP)), 0.75)
        # parts drawn in front (with the visible half of their inner line) hide some of it: hairlines left beside
        # them go, ends they cut stay square (they run on behind the front part), and specks are dropped
        if i + 1 < len(parts):
            cover = dilate(union([p for _, p, _, _ in parts[i + 1:]]), INNER / 2)
            vis = diff(hl, cover)
            vis = inter(dilate(erode(vis, 0.75), 1.1), vis)   # 1.1 > 0.75 x sqrt 2: corners at the cut stay square
            hl = union([drop_small(vis, MIN_HL), inter(hl, cover)])
        else: hl = drop_small(hl, MIN_HL)
        if not empty(shade): out.append(f'<path style="fill:var({Sv})" d="{dpath(shade)}"/>')
        # parts in the darker accent tone (the knight's far ear, behind the head) sit in shadow: no highlight
        if role != 'acc' and not empty(hl): out.append(f'<path style="fill:var(--hi)" d="{dpath(hl)}"/>')
    for b in CARVE.get(t, []):
        out.append(f'<path style="fill:var(--shade)" d="{b.d()}"/>')
    for b in DET.get(t, []):
        out.append(f'<path style="fill:var(--det,var(--ol))" d="{b.d()}"/>')
    sid = sid or f'pc-{t}{"-l" if lift else ""}'
    return f'<symbol id="{sid}" viewBox="0 0 100 100">' + ''.join(out) + '</symbol>'

if __name__ == '__main__':
    # default: draw from masters.py. With --from-svg DIR: draw from hand-edited master SVGs (see svgio.py).
    if '--from-svg' in sys.argv:
        import svgio
        P, DET, CARVE, SUB, BAND = svgio.load(sys.argv[sys.argv.index('--from-svg') + 1])
    syms = ''.join(build(t) for t in 'KQRBNP') + build('N', True) + build('Q', True)
    import small
    small.P, small.DET, small.CARVE = P, DET, CARVE
    syms += ''.join(small.build(t) for t in 'KQRBNP')
    os.makedirs(HERE + '/out', exist_ok=True)
    open(HERE + '/out/symbols.svg', 'w').write(syms)
    print(len(syms))
