import os, sys; HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
import importlib, masters; importlib.reload(masters)
from masters import P, DET, TOP, BASE
order = 'PRNBQK'
def guides():
    g = ''.join(f'<line x1="0" y1="{i}" x2="100" y2="{i}" stroke="#e6e1d8" stroke-width=".15"/><line x1="{i}" y1="0" x2="{i}" y2="100" stroke="#e6e1d8" stroke-width=".15"/>' for i in range(0, 101, 5))
    g += f'<line x1="50" y1="0" x2="50" y2="100" stroke="#c9c2b6" stroke-width=".2"/>'
    g += f'<line x1="0" y1="{BASE}" x2="100" y2="{BASE}" stroke="#d94c3d" stroke-width=".25"/>'
    for k, y in TOP.items(): g += f'<line x1="0" y1="{y}" x2="100" y2="{y}" stroke="#3a7bcb" stroke-width=".12" stroke-dasharray=".8 .8"/><text x="1" y="{y-0.4}" font-size="2" fill="#3a7bcb">{k}</text>'
    return g
def big(t):
    s = f'<svg viewBox="0 0 100 100" width="520" height="520" style="background:#fff">{guides()}'
    for name, b, role in P[t]:
        s += f'<path d="{b.d()}" fill="{"#d9cfc0" if role=="acc" else "#f1ece3"}" stroke="#2a1f19" stroke-width=".35" fill-opacity=".85"/>'
    for b in DET.get(t, []): s += f'<path d="{b.d()}" fill="#2a1f19"/>'
    for name, b, role in P[t]:
        on, hd = b.nodes()
        for a, c in hd: s += f'<line x1="{a[0]}" y1="{a[1]}" x2="{c[0]}" y2="{c[1]}" stroke="#3a7bcb" stroke-width=".18"/><rect x="{c[0]-.45}" y="{c[1]-.45}" width=".9" height=".9" fill="#3a7bcb"/>'
        for p in on: s += f'<circle cx="{p[0]}" cy="{p[1]}" r=".55" fill="#d94c3d"/>'
    return s + '</svg>'
def flat(t, px, light):
    s = f'<svg viewBox="0 0 100 100" width="{px}" height="{px}" style="background:{"#f3eece" if light else "#5a9b64"}">'
    s += '<g>' + ''.join(f'<path d="{b.d()}" fill="{"#f8f3e6"}" stroke="#3a2a20" stroke-width="2.6" paint-order="stroke" stroke-linejoin="round"/>' for n, b, r in P[t]) + '</g>'
    for b in DET.get(t, []): s += f'<path d="{b.d()}" fill="#3a2a20"/>'
    return s + '</svg>'
html = '<html><body style="margin:16px;background:#f7f4ee;font:13px sans-serif">'
html += '<div style="display:flex;flex-wrap:wrap;gap:8px">' + ''.join(big(t) for t in order) + '</div>'
for px in (120, 64, 40):
    html += '<div style="display:flex;margin-top:8px">' + ''.join(flat(t, px, i % 2 == 0) for i, t in enumerate(order)) + '</div>'
html += '</body></html>'
open(HERE + '/construct.html', 'w').write(html)
