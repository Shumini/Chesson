# Third-party material

| Component | Author | Licence | Used for |
| --- | --- | --- | --- |
| cburnett piece set (`apps/ui/static/pieces/cburnett`) | Colin M.L. Burnett, via the Lichess repository | GPL-2.0-or-later | Default pieces |
| chessground (`@lichess-org/chessground` 10.1.1), including its `chessground.base.css` | The Lichess team and contributors | GPL-3.0-or-later | Board rendering, drag and drop, arrows (see ADR 0004) |
| shakmaty, pgn-reader | Niklas Fiekas | GPL-3.0-or-later | Chess rules and PGN parsing |
| Stockfish (bundled in a later phase) | The Stockfish developers | GPL-3.0 | Analysis engine |

Rust and JavaScript dependency licences are checked in CI with `cargo-deny`.
A generated notices screen will ship inside the app before the first release.
