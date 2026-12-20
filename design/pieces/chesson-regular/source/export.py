"""Rebuild the whole Chesson Regular set into the folder above this one.

    python3 export.py                      # draw from masters.py
    python3 export.py --from-svg ../masters  # draw from hand-edited master SVGs

Writes ../chesson-regular-sprite.svg, ../themes.css, the app's piece files (app.py, which also holds the
standalone shaded SVGs that used to go to ../shaded/) and,
when drawing from masters.py, ../masters/ and ../construction.html. Needs skia-pathops and fontTools."""
import os, sys, shutil, subprocess
HERE = os.path.dirname(os.path.abspath(__file__)); ROOT = os.path.dirname(HERE); sys.path.insert(0, HERE)
args = sys.argv[1:]
subprocess.run([sys.executable, os.path.join(HERE, 'shade3.py'), *args], check=True)
import masters, svgio
sym = open(os.path.join(HERE, 'out', 'symbols.svg')).read()
# the sprite is a standalone SVG document, so <use href="chesson-regular-sprite.svg#pc-N"> can point into it
open(os.path.join(ROOT, 'chesson-regular-sprite.svg'), 'w').write(f'<svg xmlns="http://www.w3.org/2000/svg">{sym}</svg>\n')
shutil.copy(os.path.join(HERE, 'themes.css'), os.path.join(ROOT, 'themes.css'))
if '--from-svg' in args:
    print('drew from the master SVGs; masters/ and construction.html were left as they are')
else:
    svgio.export(os.path.join(ROOT, 'masters'), masters.P, masters.DET, masters.TOP, masters.BASE, masters.CARVE, masters.SUB, masters.BAND)
    subprocess.run([sys.executable, os.path.join(HERE, 'construct.py')], check=True)
    shutil.move(os.path.join(HERE, 'construct.html'), os.path.join(ROOT, 'construction.html'))
subprocess.run([sys.executable, os.path.join(HERE, 'app.py'), *args], check=True)
print('exported to', ROOT)
