# Sounds of the app

`python3 design/sounds/make_sounds.py` makes the three sounds in `apps/ui/src/lib/sounds` (FR-UI-08) from the
recordings in `recordings`. They are chess pieces put on a board, recorded by JJTaynos and published on Freesound under
[CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/). The licence was checked on the page of each recording on
25 December 2026.

| Recording | Cut from | At | Used in |
| --- | --- | --- | --- |
| `put-down.wav` | [Chess Pieces Move (Far)](https://freesound.org/people/JJTaynos/sounds/733932/) | 14.36 s | Move |
| `touch.wav` | [Chess Pieces Move (Close)](https://freesound.org/people/JJTaynos/sounds/733927/) | 40.95 s | Capture |
| `put-down-hard.wav` | [Chess Pieces Move (Close)](https://freesound.org/people/JJTaynos/sounds/733927/) | 38.43 s | Capture |
| `knock-1.wav` | [Chess Pieces Move (Far)](https://freesound.org/people/JJTaynos/sounds/733932/) | 30.51 s | Check |
| `knock-2.wav` | [Chess Pieces Move (Far)](https://freesound.org/people/JJTaynos/sounds/733932/) | 25.08 s | Check |

Each file holds the 0.06 s before that time and the 0.4 s after it, as one channel of 16 bits at 48 kHz. They are cut
from the high-quality previews of Freesound, which are MP3 files; the full files need an account there.

A new recording needs CC0 as its licence, or another one that `THIRD_PARTY.md` allows, and a row here and there. The
script stops when a sound would be cut off at its peak, and `sounds.test.ts` checks the files that the app plays.
