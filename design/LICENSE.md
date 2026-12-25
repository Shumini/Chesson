# Licence of Chesson's own art

> **Decided by the project owner on 22 December 2026 ([#42](https://github.com/Shumini/Chesson/issues/42)).**
> This file is the one place that sets the licence of Chesson's own art. To change it, edit the licence line below
> and the matching row in [`THIRD_PARTY.md`](../THIRD_PARTY.md), nothing else.

**Licence: [Creative Commons Attribution-ShareAlike 4.0 International](https://creativecommons.org/licenses/by-sa/4.0/)
(SPDX `CC-BY-SA-4.0`).**

It covers the artwork drawn for Chesson, wherever it is stored:

- the Chesson Regular piece set: `design/pieces/chesson-regular/` (masters, sprite, palettes, construction drawings
  and the scripts that draw them) and the files exported from it into `apps/ui/static/pieces/chesson-regular/`;
- the app icon: `design/app-icon/` and the files made from it in `apps/desktop/icons/`;
- the seals of the kinds of moves: their shapes in `apps/ui/src/lib/review/seals.ts` and `Seal.svelte`, and their
  colours in `apps/ui/src/app.css`;
- the board themes and piece palettes (square, shadow, coordinate and edge colours) in `apps/ui/src/app.css`
  and `design/pieces/chesson-regular/themes.css`.

Copyright 2026 the Chesson authors.

The sounds of the beta, `apps/ui/src/lib/sounds/*.wav`, are under
[CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) (SPDX `CC0-1.0`) instead, as FR-UI-08 asks: anyone may
use them for anything. `design/sounds/make_sounds.py` cuts them out of recordings that are CC0 themselves;
[`sounds/README.md`](sounds/README.md) lists those.

CC BY-SA 4.0 is one-way compatible with GPLv3 (see the
[Creative Commons compatibility list](https://creativecommons.org/share-your-work/licensing-considerations/compatible-licenses/)),
so the art can ship inside the GPL-3.0-or-later app, and anyone can reuse it with attribution under the same terms.
The code in this repository, including the Python and CSS that draw the pieces, is GPL-3.0-or-later
(see [`LICENSE`](../LICENSE)); where a file is both, either licence may be used.

Third-party art is not covered here; it is listed with its own licence in `THIRD_PARTY.md`. No NonCommercial
licence may ship (NFR-LEG-02).
