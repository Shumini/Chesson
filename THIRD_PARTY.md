# Third-party material

Chesson's own art is not third-party material, but it is listed here because it has its own licence:

| Component | Author | Licence | Used for |
| --- | --- | --- | --- |
| Chesson Regular piece set, board themes and piece palettes (`design/pieces/chesson-regular`, `apps/ui/static/pieces/chesson-regular`) | The Chesson authors | CC-BY-SA-4.0, proposed until the owner decides ([#42](https://github.com/Shumini/Chesson/issues/42)); see [`design/LICENSE.md`](design/LICENSE.md) | Default pieces and boards |

No NonCommercial piece set (such as the Lichess sets under CC BY-NC-SA) is shipped or bundled.

## Third-party components

| Component | Author | Licence | Used for |
| --- | --- | --- | --- |
| cburnett piece set (`apps/ui/static/pieces/cburnett`; its knight is also in the app icon, `apps/desktop/icons`) | Colin M.L. Burnett, via the Lichess repository | GPL-2.0-or-later | Alternative piece set, app icon |
| chessground (`@lichess-org/chessground`), including its `chessground.base.css` | The Lichess team and contributors | GPL-3.0-or-later | Board rendering, drag and drop, arrows (see ADR 0004) |
| shakmaty, pgn-reader | Niklas Fiekas | GPL-3.0-or-later | Chess rules and PGN parsing |
| Stockfish (bundled in a later phase) | The Stockfish developers | GPL-3.0 | Analysis engine |
| Inter typeface (`@fontsource-variable/inter`, bundled with the UI) | The Inter Project Authors; packaged by Fontsource | OFL-1.1 | UI typeface |
| Lucide icons (`@lucide/svelte`) | Lucide Icons and contributors | ISC | UI icons |
| shadcn-svelte components (copied into `apps/ui/src/lib/components/ui`) and `shadcn-svelte/tailwind.css` | Hunter Johnston and contributors | MIT | UI components, adapted to Chesson's tokens |
| Bits UI | Hunter Johnston | MIT | Accessible component primitives |
| Paneforge | Hunter Johnston; Brian Vaughn (react-resizable-panels) | MIT | Resizable panes |
| svelte-sonner | Robert Soriano | MIT | Toasts |
| mode-watcher | Hunter Johnston, Svecosystem | MIT | Light and dark mode |
| tailwind-variants | Tailwind Variants contributors | MIT | Component variant classes |
| cn | shadcn | MIT | Class name merging |
| tw-animate-css | Luca Bosin | MIT | Enter and exit animations |
| `@internationalized/date` | Adobe | Apache-2.0 | Dates in Bits UI components |

## Test data (not shipped)

| Data | Source | Licence | Used for |
| --- | --- | --- | --- |
| Perft suite `chess960.perft` (`crates/chess-core/tests/perft`), copied unchanged from shakmaty 0.30.3 | Niklas Fiekas; positions and counts from Ethereal's `fischer.epd` (Andrew Grant) and the Chess Programming Wiki, as the file's header says | GPL-3.0-or-later | Move generation tests (NFR-FUNC-01) |
| Perft suite `tricky.perft` (`crates/chess-core/tests/perft`), copied unchanged from shakmaty 0.30.3 | Niklas Fiekas; positions from the Chess Programming Wiki and TalkChess threads named in the file | GPL-3.0-or-later | Move generation tests (NFR-FUNC-01) |
| Perft counts in `standard.perft` | Chess Programming Wiki, "Perft Results" | Facts, not copyrightable | Move generation tests (NFR-FUNC-01) |

Rust dependency licences are checked in CI with `cargo-deny`. JavaScript runtime dependencies,
including transitive ones (runed, svelte-toolbelt, Floating UI, tabbable, style-to-object: all MIT),
can be listed with `pnpm --filter @chesson/ui licenses list --prod`.
This file is maintained by hand until CI checks it against everything the app ships ([#22](https://github.com/Shumini/Chesson/issues/22)).
A generated notices screen will ship inside the app before the first release ([#27](https://github.com/Shumini/Chesson/issues/27)).
Sounds are not chosen yet ([#38](https://github.com/Shumini/Chesson/issues/38)).
