# ADR 0002: GPL-3.0-or-later, sold once for 5 euro per store

Date: 2026-12-17. Status: accepted.

## Decision

The project is open source under GPL-3.0-or-later. Official signed builds cost a
one-time 5 euro per store family (desktop key, App Store, Google Play).

## Consequences

- We can use the strongest GPL chess components (Stockfish, shakmaty, chessground).
- Anyone may build the app from source for free; the licence check is a courtesy.
- App Store distribution follows the precedent of Lichess Mobile and Stockfish Chess.
- Dependency licences must be GPL-compatible; `deny.toml` enforces the allow-list.
