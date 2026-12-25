# Sounds of the app

`python3 design/sounds/make_sounds.py` makes the three sounds in `apps/ui/src/lib/sounds` (FR-UI-08) from the
recordings in `recordings`. They are chess pieces put on a board, recorded by simone_ds and published on Freesound under
[CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/). The licence was checked on the page of the recording on
25 December 2026.

All are cut from [chess pieces.wav](https://freesound.org/people/simone_ds/sounds/366065/).

| Recording | At | Used in |
| --- | --- | --- |
| `put-down.wav` | 8.12 s | Move, check |
| `touch.wav` | 18.72 s | Capture |
| `put-down-hard.wav` | 2.57 s | Capture |
| `knock.wav` | 14.47 s | Check |

Each file holds the 0.06 s before that time and the 0.4 s after it, as one channel of 16 bits at 48 kHz. They are cut
from Freesound's high-quality preview, which is an MP3 file; the full file needs an account there.

A new recording needs CC0 as its licence, or another one that `THIRD_PARTY.md` allows, and a row here and there. The
script stops when a sound would be cut off at its peak, and `sounds.test.ts` checks the files that the app plays.
