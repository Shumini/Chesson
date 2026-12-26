# Chesson (working name)

A local-first chess improvement app for players rated 800 and up, for Windows,
macOS, Linux, iOS and Android. Your games, analysis and training stay on your
devices. Open source under the GPL-3.0.

> Status: Phase 1. The desktop version is being built and is not ready for users yet.
> "Chesson" and the bundle identifier `app.chesson.desktop` are placeholders until the final name is chosen
> ([#28](https://github.com/Shumini/Chesson/issues/28)). [One file sets both](docs/specs/app-name.md).

To try a test version, once there is one: [Installing Chesson](docs/install.md). What the app sends to whom:
[Privacy](PRIVACY.md).

## What is here

| Path | What it is |
| --- | --- |
| `crates/chess-core` | Rules, FEN, SAN/UCI, PGN parsing with clock times, position keys. Pure, no I/O. |
| `crates/engine` | UCI protocol parser and async driver for engines such as Stockfish. |
| `crates/analysis` | Scoring model: win probability, move accuracy, labels, game accuracy. |
| `crates/store` | SQLite storage with forward-only migrations; keeps each game once. |
| `crates/backup` | The library's file: opening it, daily backups, restoring one, export, and deleting everything. |
| `crates/import` | Imports PGN files, folders and pasted text into the store. |
| `crates/review` | Reviews games: asks the engine, has the moves judged and keeps the result. |
| `crates/online` | Fetches games from Chess.com and Lichess and stores them. |
| `crates/net` | The only way to the network: allowed sites, waiting times, offline mode. |
| `crates/jobs` | Runs long work, such as imports and reviews, in the background: queue, pause, retry, restart. |
| `crates/secrets` | Keeps tokens in the system's keychain. |
| `crates/logs` | Writes the app's log to small files on this computer, without tokens or keys. |
| `crates/identity` | What the app is called and where its project is, read from the configuration of the installers. |
| `crates/training` | Training logic: the Glicko-2 puzzle rating, and how a puzzle is solved. Pure, no I/O. |
| `crates/puzzles` | The puzzle packs on the player's computer: the signed list, download, installing, and choosing a puzzle. |
| `crates/puzzle-pack` | Builds and signs the puzzle packs from the Lichess puzzle database. Not part of the app. |
| `apps/desktop` | Tauri 2 shell. Thin commands that call the crates; exports typed TS bindings. |
| `apps/ui` | Svelte 5 + SvelteKit 3 single-page UI with an accessible board. |
| `docs/adr` | Architecture decision records. |
| `docs/requirements` | What to build: the approved requirements and their change log. |
| `docs/specs` | One spec per feature slice. |
| `docs/spec` | Specifications that several slices share, starting with the scoring model. |
| `tools` | The checks that CI runs, such as requirement IDs, crate dependencies and licences, the end-to-end tests, and the download of Stockfish. |

## Requirements

- Rust 1.100 (pinned in `rust-toolchain.toml`; `rustup` installs it automatically)
- Node 24 or newer and pnpm 12. The pnpm version is pinned in `package.json`: on Node 24,
  `corepack enable` installs it; on newer Node, which no longer ships Corepack, see
  <https://pnpm.io/installation>.
- Platform prerequisites for Tauri 2: <https://v2.tauri.app/start/prerequisites/>
- Optional: [`just`](https://just.systems) as a task runner

## Common tasks

```sh
pnpm install          # once
pnpm dev              # run the desktop app with hot reload
just check            # everything CI checks
just bindings         # regenerate TypeScript types after changing a command
pnpm build            # build installers for this OS
```

## Principles

- Rust owns all logic; the UI only renders and forwards intent.
- Every Tauri command is typed end to end through generated bindings.
- No telemetry. Network access only for imports, data packs and updates.
- Lints are strict (`clippy::pedantic`, `unsafe_code = "forbid"`) and CI runs on all three desktop OSes.

## Licence

GPL-3.0-or-later, with [a permission for Apple's App Store](LICENSE-APP-STORE.md). See [LICENSE](LICENSE) and
[THIRD_PARTY.md](THIRD_PARTY.md).
