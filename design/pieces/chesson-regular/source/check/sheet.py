"""Write sheet.html, a preview of the whole set: both sides large, a start position, and the three palettes.
    python3 check/sheet.py && node check/snap.js check/sheet.html ../preview-set.png 1080 2"""
import os
HERE = os.path.dirname(os.path.abspath(__file__)); SRC = os.path.dirname(HERE)
css = open(os.path.join(SRC, 'themes.css')).read()
sym = open(os.path.join(SRC, 'out', 'symbols.svg')).read()
def sq(t, side, light, px):
    return (f'<svg width="{px}" height="{px}" viewBox="0 0 100 100" style="display:block"><rect width="100" height="100" style="fill:var(--{"sqL" if light else "sqD"})"/>'
            f'<use href="#pc-{t}" class="{side}" width="100" height="100" style="--cast:var(--{"castL" if light else "castD"})"/></svg>')
big = ''.join(sq(t, 'w', i % 2 == 0, 170) for i, t in enumerate('PRNBQK')) + ''.join(sq(t, 'k', i % 2 == 1, 170) for i, t in enumerate('PRNBQK'))
START = ['rnbqkbnr', 'pppppppp', '........', '........', '........', '........', 'PPPPPPPP', 'RNBQKBNR']
def board(rows, px, cls):
    s = f'<div class="{cls}" style="display:grid;grid-template-columns:repeat(8,{px}px)">'
    for r, row in enumerate(rows):
        for f, c in enumerate(row):
            light = (r + f) % 2 == 0
            s += sq(c.upper(), 'w' if c.isupper() else 'k', light, px) if c != '.' else f'<svg width="{px}" height="{px}" viewBox="0 0 100 100" style="display:block"><rect width="100" height="100" style="fill:var(--{"sqL" if light else "sqD"})"/></svg>'
    return s + '</div>'
pals = ''.join(f'<div><p class="l">{n}</p>{board(START[:2] + START[6:], 40, "bt-" + b + " pp-" + p)}</div>'
               for n, b, p in (('Ivory and walnut on Tournament', 'tournament', 'ivory'), ('Pearl and graphite on Lagoon', 'lagoon', 'pearl'), ('Cream and burgundy on Maple', 'maple', 'burgundy')))
html = (f'<html><head><style>{css} body{{margin:0;padding:20px;background:#f2ede3;font:600 15px Inter,system-ui,sans-serif;color:#3b2f27;width:1040px}}'
        f' .l{{margin:14px 0 8px}} .g{{display:grid;grid-template-columns:repeat(6,170px)}} .r{{display:flex;gap:28px;align-items:flex-start}}</style></head>'
        f'<body class="bt-tournament pp-ivory"><svg width="0" height="0" style="position:absolute"><defs>{sym}</defs></svg>'
        f'<p class="l" style="margin-top:0">Chesson Regular, the final set</p><div class="g">{big}</div>'
        f'<div class="r" style="margin-top:8px">{pals}</div></body></html>')
open(os.path.join(HERE, 'sheet.html'), 'w').write(html)
