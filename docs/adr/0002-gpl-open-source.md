# ADR 0002: GPL-3.0-or-later, with paid official builds

Date: 2026-12-17, how it is sold changed 2026-12-25. Status: accepted.

## Decision

The project is open source under GPL-3.0-or-later. For computers, the
official signed build has a one-time licence (FR-LIC-01). On phones, the app is free and training needs a
subscription from the store (FR-LIC-03). Sales start at the end of phase 4.

## Consequences

- We can use the strongest GPL chess components (Stockfish, shakmaty, chessground).
- Anyone may build the app from source for free; the licence check is a courtesy.
- App Store distribution follows the precedent of Lichess Mobile and Stockfish Chess.
- The App Store's terms restrict its users in ways the GPL does not allow. The Free Software Foundation
  [objected to that in 2010](https://lwn.net/Articles/391423). Since 2026-12-22, `LICENSE-APP-STORE.md` therefore
  permits App Store copies of Chesson's own code, under section 7 of the GPL. The project owner decided this
  before anyone else contributed code, because every later contributor would have had to agree.
- A small risk remains on phones. The permission cannot cover GPL code by others that the app contains, such as
  Stockfish, shakmaty and chessground. Their authors could still object.
- Dependency licences must be GPL-compatible; `deny.toml` enforces the allow-list.
