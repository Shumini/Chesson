"""Write the piece files the app's board uses, into apps/ui/static/pieces/chesson-regular/.

    python3 app.py                       # draw from masters.py; export.py runs this too
    python3 app.py --from-svg ../masters   # draw from hand-edited master SVGs

The board (chessground) draws each piece as a background image, which cannot read CSS variables, so:
- <palette>/<side>-<piece>.svg is the piece with its palette's colours written in and no cast shadow
  (the same drawing as in the sprite);
- cast/<piece>.svg and cast/<piece>-lifted.svg are the cast shadow at rest and lifted, as plain silhouettes the
  board uses as CSS masks. The board fills them with the shadow tint of the square under the piece, which is
  what the sprite does with --cast.
Each file also fits squares of 32 px and less: a piece turns into its small size (small.py), and a cast shadow is empty.
Needs skia-pathops and fontTools, like the rest of the source."""
import os, re, sys
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
import shade3, small, svgio

REPO = os.path.abspath(os.path.join(HERE, '..', '..', '..', '..'))
OUT = os.path.join(REPO, 'apps', 'ui', 'static', 'pieces', 'chesson-regular')
PALETTES = (('pp-ivory', 'ivory-walnut'), ('pp-pearl', 'pearl-graphite'), ('pp-burgundy', 'cream-burgundy'))
SVGNS = 'http://www.w3.org/2000/svg'
CAST = re.compile(r'<path style="fill:var\(--cast\)" d="([^"]*)"/>')


def cast_path(t, lift):
    """The cast shadow of piece type t, at rest or lifted, as path data."""
    return CAST.search(shade3.build(t, lift)).group(1)


def main(args):
    if '--from-svg' in args:
        shade3.P, shade3.DET, shade3.CARVE, shade3.SUB, shade3.BAND = svgio.load(args[args.index('--from-svg') + 1])
        small.P, small.DET, small.CARVE = shade3.P, shade3.DET, shade3.CARVE
    syms = ''.join(shade3.build(t) for t in 'KQRBNP') + ''.join(small.build(t) for t in 'KQRBNP')
    css = open(os.path.join(HERE, 'themes.css')).read()
    for pal, name in PALETTES:
        svgio.standalone(syms, css, os.path.join(OUT, name), pal)
    os.makedirs(os.path.join(OUT, 'cast'), exist_ok=True)
    for t, name in svgio.NAMES.items():
        for lift, suffix in ((False, ''), (True, '-lifted')):
            with open(os.path.join(OUT, 'cast', f'{name}{suffix}.svg'), 'w') as f:
                f.write(f'<svg xmlns="{SVGNS}" viewBox="0 0 100 100" width="100" height="100">'
                        f'<style>@media (max-width:{svgio.SMALL_PX}px){{path{{display:none}}}}</style>'
                        f'<path d="{cast_path(t, lift)}"/></svg>\n')
    print('wrote the app pieces to', OUT)


if __name__ == '__main__':
    main(sys.argv[1:])
