# Chesson Regular, the final set

Chesson's own chess pieces, final after thirteen drafts (20 December 2026). These are classic Staunton shapes drawn as cubic Bezier outlines, with a flat base, one shade band, one bold highlight that stops short of the shade, and a cast shadow in a deeper tint of the square under the piece. This folder is the hand-off for the build. Everything in it can be rebuilt from `source/` with one command.

## What is in this folder

| Path | What it is |
|---|---|
| `chesson-regular-sprite.svg` | The sprite the app uses: symbols `pc-K` to `pc-P`, plus lifted `pc-N-l` and `pc-Q-l` for dragging and the small size, `pc-K-s` to `pc-P-s`. Colours come from CSS variables. |
| `themes.css` | The boards (`.bt-*`) and palettes (`.pp-*`) the sprite reads. `.w` and `.k` pick the side. |
| `masters/` | One editable SVG per piece type. This is the drawing itself, with no shading. |
| `apps/ui/static/pieces/chesson-regular/<palette>/` | Twelve standalone SVGs for each palette: `ivory-walnut` (the default), `pearl-graphite` and `cream-burgundy`. The app's board draws these, and they are ready to drop into a document. Each file holds both sizes and shows the small one when it is drawn at 32 px or less. They have no cast shadow, because the shadow's tint depends on the square under the piece. |
| `apps/ui/static/pieces/chesson-regular/cast/` | Each piece's cast shadow at rest and lifted, as plain silhouettes. The board uses them as CSS masks and fills them with the shadow tint of the square under the piece. |
| `construction.html` | Construction drawings with every point and handle. |
| `preview-set.png` | Not committed: the set in the default palette, and a start position in each palette. Build it with the command under Rebuilding. |
| `source/` | The scripts that draw, shade and export the set. |

## Using the sprite

```html
<svg viewBox="0 0 100 100" class="bt-tournament pp-ivory">
  <rect width="100" height="100" style="fill:var(--sqL)"/>
  <use href="chesson-regular-sprite.svg#pc-N" class="w" style="--cast:var(--castL)"/>
</svg>
```

- **Side.** `class="w"` draws a white piece and `class="k"` a black one.
- **Square.** Set `--cast` to `var(--castL)` on a light square and `var(--castD)` on a dark one, so the shadow takes the square's tint.
- **Dragging.** While a piece is dragged, use `pc-N-l` or `pc-Q-l`, whose shadow sits further off. The other pieces' lifted drawings come from the same `build(t, lift=True)` call in `source/shade3.py`, when the build needs them.

## How a master file is laid out

- **Grid.** The viewBox is `0 0 100 100`, one chess square. Every piece stands on the baseline at y 88.5, centred on x 50.
- **`<g id="parts">`** holds one closed path per part, drawn back to front: body, head or crown, collar, foot band. The path ids are the part names.
- **Accent parts.** An id starting with `acc-` marks an accent part. Today that is only the knight's far ear. It takes the palette's accent colours.
- **`<g id="regions">`** holds the shading regions of a part carved from one piece. Today that is the pawn's head, back to front: `head-1` is the ball and `head-2` the collar. They shape the shading only and never draw an outline. Each region's id is its part id, a dash and its place in the order.
- **`<g id="bands">`** holds a drawn lit face for a part that shades as one solid although its outline is notched. Today that is only the rook's turret, id `top`. The part's shade band is the part minus this shape. It is a guide only and never drawn.
- **`<g id="carves">`** holds carved shadows, drawn in the piece's own shade colour with no outline: the knight's eye socket and nostril. The knight has no eyeball.
- **`<g id="details">`** holds the small dark marks: the bishop's slit.
- **`<g id="guides">`** holds the baseline, the piece's top line and the centre line. It is ignored on import.

## Proportions

| | Pawn | Rook | Knight | Bishop | Queen | King |
|---|---|---|---|---|---|---|
| Top (y) | 18.9 | 13.3 | 10.4 | 10.0 | 9.4 | 7.6 |
| Height, % of square | 69.6 | 75.2 | 78.1 | 78.5 | 79.1 | 80.9 |
| Base width | 53 | 58 | 56.8 | 53.6 | 61.2 | 61.2 |

- **Shared basement (pawn, rook, knight, bishop).** The constants are at the top of `masters.py`. The body turns from concave to convex on y 73.5. It swells 6.0 into round hips that land upright on y 81.6, then steps out 1.4 onto a foot band down to the baseline. There are no rings. `bell()` builds each body and `foot()` each band. The flare's first handle sits where the neck line meets the shared turning tangent (slope 2.59/3.56), so every body passes the turn with zero curvature.
- **King and queen** are the sixth-issue drawings: a slim concave stem, a ring from 75.8 to 81.2 and a slab from 80.6. The king's head sits 2.0 lower on the same stem, which is compressed above the ring.
- **Height ladder.** `LIFT` and the two scales at the top of `masters.py` set it. Each drawing keeps its own coordinates (`DRAW_TOP`), and `lifted()` scales and raises its head:
  - Pawn: head and collar scaled 1.10 about the collar bottom and raised 3.0. The foot half-width is 26.5, and the head share stays 62%.
  - Rook: turret scaled 1.05 about the band bottom and raised 5.6.
  - Knight: head, ears, mane and carves raised 2.2.
  - Bishop: mitre scaled 0.975 and raised 1.8. The collar bottom stays at 57.6.
- `TOP` is measured from the finished drawings.
- **The knight's** head is built on the classic horse-head construction: a cheek circle for the jowl (centre 47.4, 45.8, radius 11.5) and a muzzle circle (25.2, 53, radius 6.4) on a head axis tilted about 37 degrees. A straight forehead-and-nose line joins them above and the jaw below. The eye sits a third of the way from poll to nose, just under the top line, and the throatlatch is behind the jowl. The mane has three broad locks that flick back and down. Head, neck and mane are one part, `knight_neck()` in `masters.py`: the union of the head and mane outlines, so no line divides them. It is shaded as one solid, with one band along its back edge: the mane's locks read from the band's scalloped edge, and no shadow runs between head and mane. Only the eye socket and the nostril are carved, in the piece's shade colour; the cheek reads from the jowl's bump in the jaw line. The closed mouth is a small notch, with the lower lip set back under the upper.
- **The rook's** merlons and turret are one part, `rook_turret()` in `masters.py`: one outline, with a fillet of 1.0 at each floor of the gaps, so no line crosses the turret.
- **The pawn's** ball is a circle of radius 13.9 at (50, 32.8), about half the width of its foot. The collar is a rounded cushion with a flat top and a tucked underside. Ball and collar are one part, `pawn_head()` in `masters.py`. The ball runs past its equator into a concave fillet of radius 1.3 that is tangent to both the ball and the collar's flat top, so the outline has no corner and no line inside it. Under a short neck, the bell curves in, then swells out into round hips through the shared basement.

## Pawn reference study

- **Taken from the Chess.com pawn:** proportions only, which every Staunton pawn shares. The head is about half the foot width, the collar a little wider than the head, the neck short, and the bell low.
- **Our own:** every curve is drawn fresh here. The collar is a rounded cushion, where theirs is an angular flange with pointed wings. The bell steps onto a foot band, where theirs runs to the ground. The outline weight and shading are ours. Nothing was traced, and no Chess.com image is stored in these folders.
- **Similarity check:** both outlines are scaled to the same height and centred on the baseline, then compared by intersection over union. Ours scores 0.938 against the Chess.com pawn. Staunty scores 0.950 and Maestro 0.948, and cburnett and Fresca score 0.944 against each other. The likeness is at the level of the shared Staunton type. This is a design check, not legal advice.

## Outline and shading

All values are in grid units. The shading is locked from the second issue.

**Outline**
- The outer contour is the silhouette grown by 1.5. A copy shifted 0.4 right and 0.5 down is added, so the line is heavier toward the shadow side.
- Lines between parts are a 1.7 stroke under each fill, so 0.85 shows. A part carved from one piece (the pawn's head) has no line inside it.

**Shade band**
- Each part minus a copy of itself shifted left by 27% of its width and up by 10% of its height. The shift is kept between 2.6 and 9.5 across and between 1 and 3.2 down.
- Some parts or regions use their own shift (`SHIFT` in `shade3.py`): the knight's head, neck and mane 9.5 across, like the other large parts, and 0 down, so the band runs only down the back edge; and the king's cross 1.8 and 1.0, sized from its upright so the band doesn't swallow it.
- The queen's crown takes its band from its outline with the gaps between the points filled in (closed by 6.0), so only its outer edge is shaded.
- The rook's turret shades as one round block, not merlon by merlon. Its band is the turret minus a drawn lit face (`BAND` in `masters.py`, `<g id="bands">` in the master): the turret filled in to a plain block, moved left until its right edge sits on the right merlon's left edge, and up by 10% of its height. So the right merlon lies wholly in shade.
- A part carved from one piece is shaded as its regions, back to front (`SUB` in `masters.py`). Each region gets the band and highlights of its own size where no region in front covers it. On the pawn the collar is in front, so its lit top edge runs straight under the ball. Outline that no region covers, the two fillets, takes only the side of the back region's band. So the fillet on the shadow side is shaded and the one on the lit side stays lit.

**Highlights**
- The part minus a copy shifted 3.0 right and 2.8 down, kept 1.0 inside the outline, then opened by 0.75, so strips narrower than 1.5 go.
- White and black get the same single highlight. There is no second step.
- It stops 0.7 short of the shade band and of the carved shadows, with round ends. Light never touches shadow.
- Where a part in front hides some of it, hairlines left beside that part go and the ends it cuts stay square, as if the highlight ran on behind it.
- Pieces under 1.5 square units are dropped as specks.
- Accent parts (the knight's far ear, behind the head) sit in shadow and take no highlight.

**Cast shadow**
- The outlined silhouette shifted 4.6 right and 3.6 down, in a darker tint of the square under it.
- The lifted pose shifts it 8.5 right and 10.5 down.

## The small size

Squares of 32 px and less take a simpler drawing, made from the same masters by `source/small.py`. What can't be read at
that size goes, and what tells the pieces apart grows.

- **Outline.** One contour of 2.7 round the whole piece, 1.8 times as heavy as the regular one, with 0.5 and 0.6 more
  toward the shadow side. That is about two thirds of a pixel at 24 px per square. There is no line inside a piece.
- **Shade and highlight.** One band, shifted 9.0 and 2.4, and one highlight, shifted 7.0 and 2.0, for the whole piece. Bits
  of light under 20 square units go. There is no cast shadow, and the knight's far ear has the piece's own colour.
- **Queen.** Three points with pearls 1.25 times as large. At 24 px five points close up into a bar.
- **King.** The cross is 1.35 times as wide and 1.12 times as high, so its arms stay clear of the outline.
- **Bishop and knight.** The slit and the eye are larger and in the outline's colour. The nostril goes.

The files choose by themselves: a media query in an SVG image asks for the width that the image is shown at. So boards,
the promotion chooser and the previews in Settings all get the right size, on screens of every pixel density. Chromium
rounds that width to whole pixels and WebKit doesn't, so between 32 and 32.5 px they may differ.

## Rebuilding and editing

Run everything from `source/`.

| Command | What it does |
|---|---|
| `python3 export.py` | Draws from `masters.py` and rewrites every file in this folder and the app's piece files in `apps/ui/static/pieces/chesson-regular/`. |
| `python3 export.py --from-svg ../masters` | Draws from hand-edited master SVGs. It leaves `masters/` and `construction.html` as they are. |
| `python3 check/sheet.py && node check/snap.js check/sheet.html ../preview-set.png 1080 2` | Redraws the preview. |

**Editing a master file**
1. Open a file from `masters/` in Figma, Inkscape or Illustrator.
2. When you save:
   - keep the viewBox at `0 0 100 100`;
   - keep the group ids, part ids, region ids and band ids;
   - keep each part as one closed path, converting shapes to paths.

   Transforms and any path commands are fine.
3. Run the `--from-svg` command above.

**Source of truth.** `masters.py` is the source of truth until someone first edits the SVGs by hand. After that, the SVGs are the source of truth, and `masters.py` should no longer be edited. A round trip through the SVGs moves points by at most 0.01 units of rounding.

**Requirements**
- Python 3 with `skia-pathops` (0.9.2) and `fontTools` (4.69).
- Node with Playwright, only for the preview.

## In the app

The board uses chessground, which draws each piece as a background image. A background image cannot read CSS
variables, so the app does not use the sprite. Instead `source/app.py` writes the twelve pieces of each palette with
their colours written in, and each piece's cast shadow as a silhouette. The board draws the shadow as a mask filled
with the board's light-square or dark-square tint, picked from the square the piece stands on, and crossfades to the
lifted shadow while a piece is dragged. The figurines in notation can use the sprite.

## Still to do

- **Licence.** The artwork is CC BY-SA 4.0, decided on 22 December 2026
  ([#42](https://github.com/Shumini/Chesson/issues/42)). [`design/LICENSE.md`](../../LICENSE.md) is the one place that sets it.
- **Refinement.** The set keeps being refined in-house, with an illustrator's review before the paid 1.0 if the budget
  allows.

## History

The drafts that led here, thirteen issues from 17 to 20 December 2026, are kept outside the repository in the project's design files. The [art direction page](https://claude.ai/artifact/YRbPf4R5CtASpJUF49vkWJ) explains each round.
