# Third-party material

Chesson's own art is not third-party material, but it is listed here because it has its own licence:

| Component | Author | Licence | Used for |
| --- | --- | --- | --- |
| Chesson Regular piece set, board themes and piece palettes (`design/pieces/chesson-regular`, `apps/ui/static/pieces/chesson-regular`) | The Chesson authors | CC-BY-SA-4.0, see [`design/LICENSE.md`](design/LICENSE.md) | Default pieces and boards |
| App icon (`design/app-icon`, `apps/desktop/icons`), a close-up of the Chesson Regular knight | The Chesson authors | CC-BY-SA-4.0, see [`design/LICENSE.md`](design/LICENSE.md) | App icon on every system |
| Seals of moves (`apps/ui/src/lib/review/seals.ts`, `Seal.svelte`) | The Chesson authors | CC-BY-SA-4.0, see [`design/LICENSE.md`](design/LICENSE.md) | The kinds of moves in a review |

No NonCommercial piece set (such as the Lichess sets under CC BY-NC-SA) is shipped or bundled.

## Third-party components

| Component | Author | Licence | Used for |
| --- | --- | --- | --- |
| cburnett piece set (`apps/ui/static/pieces/cburnett`) | Colin M.L. Burnett, via the Lichess repository | GPL-2.0-or-later | Alternative piece set |
| chessground (`@lichess-org/chessground`), including its `chessground.base.css` | The Lichess team and contributors | GPL-3.0-or-later | Board rendering, drag and drop, arrows (see ADR 0004) |
| shakmaty (`shakmaty`) | Niklas Fiekas | GPL-3.0-or-later | Chess rules and move notation |
| Stockfish 19 (`chesson-stockfish` in the installers, unchanged; [source](https://github.com/official-stockfish/Stockfish/tree/sf_19), commit `edb0d9d`) | The Stockfish developers | GPL-3.0-or-later | Analysis engine (ADR 0021) |
| Google Sans Flex typeface (`@fontsource-variable/google-sans-flex`, bundled with the UI) | The Google Sans Flex Project Authors; packaged by Fontsource | OFL-1.1 | UI typeface |
| Names of openings (`crates/chess-core/data/openings`), copied unchanged from [chess-openings](https://github.com/lichess-org/chess-openings) at commit `48a8c0e` | The Lichess team and contributors | CC0-1.0 | Opening names and codes (FR-REV-13) |
| Sounds (`apps/ui/src/lib/sounds`), cut from [Chess Pieces Move (Close)](https://freesound.org/people/JJTaynos/sounds/733927/) and [Chess Pieces Move (Far)](https://freesound.org/people/JJTaynos/sounds/733932/) by `design/sounds/make_sounds.py` | JJTaynos, via Freesound | CC0-1.0 | Sounds of a move, a capture and a check in the beta |
| Lucide icons (`@lucide/svelte`) | Lucide Icons and contributors | ISC | UI icons |
| shadcn-svelte components (copied into `apps/ui/src/lib/components/ui`) and `shadcn-svelte/tailwind.css` | Hunter Johnston and contributors | MIT | UI components, adapted to Chesson's tokens |
| Bits UI (`bits-ui`) | Hunter Johnston | MIT | Accessible component primitives |
| svelte-sonner (`svelte-sonner`) | Robert Soriano | MIT | Toasts |
| mode-watcher (`mode-watcher`) | Hunter Johnston, Svecosystem | MIT | Light and dark mode |
| tailwind-variants (`tailwind-variants`) | Tailwind Variants contributors | MIT | Component variant classes |
| cn (`cn`) | shadcn | MIT | Class name merging |
| tw-animate-css (`tw-animate-css`) | Luca Bosin | MIT | Enter and exit animations |
| `@internationalized/date` | Adobe | Apache-2.0 | Dates in Bits UI components |
| Svelte (`svelte`) | Rich Harris and the Svelte contributors | MIT | UI framework; its runtime is in the UI bundle |
| SvelteKit (`@sveltejs/kit`), with devalue | The Svelte contributors | MIT | App framework; its client router is in the UI bundle |
| Tailwind CSS (`tailwindcss`) | Tailwind Labs | MIT | Its base styles and utilities are in the UI stylesheet |
| Paraglide (`@inlang/paraglide-js`) | inlang | MIT | Writes the functions for the texts of the UI, with a small runtime of its own (ADR 0018) |
| Tauri (`tauri`, `@tauri-apps/api`), with wry and tao (tao: Apache-2.0) | The Tauri Programme within The Commons Conservancy | Apache-2.0 OR MIT | Desktop and mobile shell, web view and windows |
| Rust standard library | The Rust Project | MIT OR Apache-2.0 | Part of every Rust program |

This file lists assets, and the components worth naming. Every crate and npm package that ships is in the list
that `pnpm licences:check --out <file>` generates, with its version and licence; CI keeps that list as the
`licences` artifact of each run. `pnpm notices` puts the same packages and the rows of this file, with their full
licence texts, into the app, where Settings shows them under About. A row that is about a package names it in
backticks, so that it isn't there twice. CI fails when:

- a shipped crate's licence is outside the allow list in `deny.toml`, or a shipped npm package's licence is outside
  that list and the asset licences (CC0-1.0, CC-BY-4.0, CC-BY-SA-4.0, OFL-1.1, GPL-2.0-or-later);
- anything is under a NonCommercial or NoDerivatives licence;
- a package declares no licence and has no row here;
- a package in the UI bundle, or one that the UI's source or stylesheets import, is not a production dependency
  of `apps/ui`;
- a file under `apps/ui/static` has no row here that names it or its folder.

Tables under a heading that ends in "(not shipped)" list material used only in development, such as test data. The
check does not read them.

## Test data (not shipped)

| Data | Source | Licence | Used for |
| --- | --- | --- | --- |
| Perft suite `chess960.perft` (`crates/chess-core/tests/perft`), copied unchanged from shakmaty 0.30.3 | Niklas Fiekas; positions and counts from Ethereal's `fischer.epd` (Andrew Grant) and the Chess Programming Wiki, as the file's header says | GPL-3.0-or-later | Move generation tests (NFR-FUNC-01) |
| Perft suite `tricky.perft` (`crates/chess-core/tests/perft`), copied unchanged from shakmaty 0.30.3 | Niklas Fiekas; positions from the Chess Programming Wiki and TalkChess threads named in the file | GPL-3.0-or-later | Move generation tests (NFR-FUNC-01) |
| Perft counts in `standard.perft` | Chess Programming Wiki, "Perft Results" | Facts, not copyrightable | Move generation tests (NFR-FUNC-01) |
| 1,967 puzzles in `puzzles.csv` (`crates/analysis/tests/explanations`) | The [Lichess puzzle database](https://database.lichess.org/#puzzles) | CC0-1.0 | Tests of tactics and explanations (FR-REV-07, FR-REV-21) |
| Four puzzles in `puzzles.csv` (`crates/puzzle-pack/tests`) | The [Lichess puzzle database](https://database.lichess.org/#puzzles) | CC0-1.0 | Puzzle pack tests (FR-TAC-09) |

Commissioned sounds replace the present ones before 1.0 ([#38](https://github.com/Shumini/Chesson/issues/38)).
