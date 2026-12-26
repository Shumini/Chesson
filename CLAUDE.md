# Chesson: instructions for Claude

Chesson (working name) is a local-first chess improvement app for players rated 800+.
Rust owns all logic; a Tauri 2 shell hosts a Svelte 5 UI. GPL-3.0-or-later.
What to build is fixed by the approved requirements in `docs/requirements/requirements.md` (IDs such as `FR-IMP-07`,
`NFR-A11Y-02`, `UF-03`). The master plan is the "Chesson: local-first Rust chess app plan" doc; ADRs in `docs/adr`
record decisions.

## Hard rules

- **The requirements are the source of truth.** Read the requirements a change touches, including their acceptance
  criteria, before writing code. Cite their IDs in the slice spec (`docs/specs`), in a `Verifies:` comment above
  each test that checks an acceptance criterion, and in the pull request's Requirements section. Build what the
  requirements ask, not more. If a requirement is missing or wrong, change `requirements.md` and its `CHANGELOG.md`
  first, under section 3.6: a Must change, a new feature or a cut needs the project owner's approval. How:
  `docs/requirements/README.md` and the `implement-requirement` skill.
- **No co-author or AI attribution lines in commit messages.** No `Co-Authored-By`, no session links.
- **No silent workarounds or temporary hacks.** If something must be deferred, pinned or worked around,
  open a GitHub issue that says why and when it is done, and link it from the code comment. Prefer the proper fix.
- **Business logic lives in `crates/`**, never in Tauri commands (`apps/desktop`) or Svelte components.
  Commands validate input, call a crate, map to a DTO.
- **Every app command is granted per window.** List it in `apps/desktop/src/command_names.rs` and grant its
  `allow-` permission only in the capabilities of the windows whose pages call it, once they do; Tauri refuses it
  everywhere else (NFR-SEC-01, ADR 0010). The `add-ipc-command` skill has the steps.
- **Every cross-boundary type is generated.** Change a command, then run `just bindings`; never hand-edit
  `apps/ui/src/lib/bindings.ts`.
- **Until the launch, the library's schema is changed in place**, in `crates/store/migrations/0001_initial.sql`, and
  `FIRST_VERSION` in `crates/store/src/migrate.rs` goes up by one. Libraries of test versions start again (ADR 0013).
- **Scoring changes** (formula or threshold) bump `SCORING_VERSION` and update `docs/spec/scoring.md`. So do changes of
  what counts as a tactic, in `docs/spec/tactics.md`.
- **UI uses design tokens only.** No arbitrary Tailwind values (`p-[13px]`), no hard-coded colours.
  Spacing, type, colour, radius and motion come from `apps/ui/src/app.css` `@theme`.
- **No text for the player in the code** (NFR-I18N-01). Labels, sentences, spoken text and toasts are messages in
  `apps/ui/messages/en.json`, used as `m.<key>()`; a message is a whole sentence with its numbers in it. Lint refuses
  the rest. Classes say `start` and `end`, not left and right, so that screens mirror for right-to-left languages;
  the board and notation keep `dir="ltr"` (NFR-I18N-04).
- **Accessibility is not optional.** Every interactive element is keyboard-reachable with a visible focus ring;
  the board stays playable by keyboard and announces moves to screen readers.
- **Third-party assets** (pieces, sounds, fonts, icons) must be CC0, CC BY 4.0, CC BY-SA 4.0, OFL or
  GPL-compatible, never NonCommercial or NoDerivatives, and be listed in `THIRD_PARTY.md`: every file under
  `apps/ui/static` needs a row that names it or its folder. `pnpm licences:check` checks this and the licence of
  every crate and npm package that ships.
- **Supply chain:** a dependency version must be 3 days old before it enters a lockfile: pnpm's `minimumReleaseAge`
  and Cargo's `registry.global-min-publish-age` (`.cargo/config.toml`) enforce it when they resolve, and
  `pnpm deps:age` checks it in CI. New npm packages also respect `engineStrict`, and a package with an install
  script needs an `allowBuilds` entry in `pnpm-workspace.yaml`; new crates must pass `cargo deny check`. Code that
  ships in the UI bundle goes in `apps/ui` `dependencies`, build and test tools in `devDependencies`, so the SBOM
  and licence checks see it. GitHub Actions are pinned to a commit SHA with the version in a trailing comment
  (`@<sha> # v5.1.0`); Dependabot (`.github/dependabot.yml`) bumps both. Policy: `docs/specs/supply-chain.md`.

## Commands

| Task | Command |
| --- | --- |
| Install JS deps | `pnpm install` |
| Run the app | `pnpm dev` |
| Everything CI checks | `just check` |
| Cited requirement IDs exist | `pnpm req:check` |
| Crate dependency rules (Cargo.toml `crate-rules`) | `pnpm crates:check` |
| Traceability report (IDs to tests) | `pnpm req:report --phase 1` |
| Check a pull request description | `pnpm req:check-pr --body-file <file>` |
| npm advisories | `pnpm audit` |
| Added dependency versions are 3 days old | `pnpm deps:age --base origin/main` |
| No dependency far behind (monthly in CI) | `pnpm deps:health` |
| Licences of everything that ships | `pnpm licences:check` |
| List of licences for the app (part of `pnpm build` and `pnpm e2e`) | `pnpm notices` |
| Version fields agree (and match a tag) | `pnpm release:version [--tag v0.2.0]` |
| Rust only | `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` |
| UI only | `pnpm format:check && pnpm check && pnpm lint && pnpm test` |
| Line coverage of `chess-core`, `analysis` and `training` (90%) | `just coverage`; needs `cargo install cargo-llvm-cov --version 0.9.4 --locked` |
| Mutation tests of what a branch changes there | `just mutants`; needs `cargo install cargo-mutants --version 27.1.0 --locked` |
| Random input for a parser (`pgn`, `fen` or `uci`), for a minute | `cargo fuzz run --sanitizer none pgn /tmp/corpus fuzz/seeds/pgn -- -max_total_time=60`; needs `cargo install cargo-fuzz --version 0.13.2 --locked` |
| End-to-end tests of the desktop app (Linux) | `pnpm e2e`, or `xvfb-run -a -s "-screen 0 1440x1000x24 -noreset" pnpm e2e` without a screen; needs what `docs/specs/test-strength.md` lists |
| Start, frames and answer to a move, on the reference machine before a release (Linux) | `pnpm measure` (`docs/specs/speed.md`) |
| Storybook (components, tokens) | `just storybook` (<http://localhost:6006>) |
| Storybook tests (every story in all four themes and on a touch screen, with axe and target sizes, and every screen with longer texts) | `pnpm --filter @chesson/ui test:storybook`; set `CHROME_PATH` to use an installed Chrome |
| The same stories in WebKit, which draws the app on Macs and Linux | `pnpm --filter @chesson/ui test:webkit`; needs `playwright install --with-deps webkit` |
| Build Storybook | `pnpm --filter @chesson/ui build-storybook` |
| Regenerate TS bindings | `just bindings` |
| Format all | `just fmt` |
| Build installers | `pnpm build` |
| Build a puzzle pack, or publish one (ask the project owner) | Actions tab, Puzzle packs; by hand: `docs/specs/rated-puzzles.md` |
| Release | Push tag `v<version>` on `main`; `.github/workflows/release.yml` reruns CI, signs and drafts it (`docs/specs/release-drafts.md`) |
| Offer a published release as an update (ask the project owner) | Actions tab, Offer an update |

While fixing failures, re-run only the failing crate or test file; run the full `just check` before pushing.

## Layout

- `crates` holds the logic. Which crate may use which: `crate-rules` in `Cargo.toml`, checked by `tools/crate-rules`
- `crates/chess-core` rules, FEN, SAN/UCI, PGN, position keys (pure, no I/O)
- `crates/engine` UCI protocol and async engine driver
- `crates/analysis` scoring model (win %, accuracy, labels), and what was wrong with a move
- `crates/store` SQLite storage and migrations
- `crates/backup` knows the library's file: everything opens it here; backups, putting one in its place (ADR 0033),
  export (ADR 0034), deleting everything, and moving it to another folder (ADR 0035)
- `crates/import` reads PGN files, folders and pasted text into the store
- `crates/net` the only way out to the network: HTTPS to a fixed list of sites, one request at a time, and Offline
- `crates/online` fetches games from Chess.com and Lichess into the store
- `crates/review` reviews games: asks the engines, has the moves judged, keeps the result (ADR 0026)
- `crates/secrets` keeps tokens in the system's keychain, and nowhere else
- `crates/identity` the name, the identifier and the address of the project, from the one place that sets them
  (`docs/specs/app-name.md`). Texts say `{app}` with `APP_NAME`, Rust says `NAME`, never the name itself
- `crates/logs` writes the log files, without tokens or keys
- `crates/jobs` runs imports, syncs and reviews in the background: pause, resume, cancel, retry, and going on
  after a restart
- `crates/training` puzzle rating with Glicko-2, and solving a puzzle (pure, no I/O)
- `crates/puzzles` the puzzle packs on this computer: their format, the signed list, download, installing, and
  choosing a puzzle (ADR 0030)
- `crates/puzzle-pack` builds and signs the puzzle packs from the Lichess database; a maintainer's tool, not part
  of the app
- `crates/release` signs the packages of a release and writes what the update channels offer; a maintainer's tool, not
  part of the app (ADR 0038)
- `crates/updates` updates of the app: looking for one, download, checking its signature, and when it is installed
  (ADR 0036). What is new in a version goes into `apps/ui/src/lib/updates/news.ts`
- `apps/desktop` Tauri shell, commands, capabilities, bindings exporter
- `apps/ui` SvelteKit SPA; `src/lib` components, `src/routes` screens, `messages` every text
- `fuzz` random input for the parsers of PGN, FEN and UCI (`docs/specs/fuzzing.md`, ADR 0039)
- `docs/requirements` the requirements baseline and its change log; `docs/specs` one spec per slice
- `tools/e2e` the end-to-end tests of the desktop app and their WebDriver client (`pnpm e2e`)
- `tools/installers` builds the installers (`pnpm build`), and in CI installs and opens the app from each one
  (ADR 0037)
- `tools/engine` the download of Stockfish for the app and the tests (`pnpm engine:fetch`)
- `tools/requirements` the requirement ID checker and traceability report (`pnpm req:*`)
- `tools/supply-chain` the release-age check (`pnpm deps:age`), the dependency health check (`pnpm deps:health`), the
  licence check (`pnpm licences:check`), the list of licences in the app (`pnpm notices`) and the release version
  check (`pnpm release:version`)

## Conventions

- Rust: edition 2024, `clippy::pedantic`, `unwrap`/`expect` only in tests, errors via `thiserror`, `pub(crate)`
  unless something truly is public API. Every public item, field and variant has a doc comment (`missing_docs`);
  `cargo doc` must build without warnings.
- Svelte 5 runes only (`$state`, `$derived`, `$props`, `$effect`); no legacy `export let` or stores for local state.
- Imports inside the UI use `#lib/...` with explicit `.ts`/`.svelte` extensions.
- Conventional Commits (`feat:`, `fix:`, `ci:`, `docs:`, `refactor:`, `test:`, `chore:`), small PRs, one slice each.
- New dependency or significant decision: add or update an ADR.

## Definition of done for a pull request

- `just check` passes locally and CI is green on Windows, macOS and Linux.
- The description follows `.github/pull_request_template.md`: the requirement IDs it implements or affects (or
  `None:` and why) and the acceptance criteria it covers. A feature slice has its spec in `docs/specs`.
- Acceptance criteria marked **T** pass as automated tests, tagged `Verifies: <ID>`.
- New logic has tests (property tests for maths and parsers).
- New UI has Storybook stories for every state, screenshots in the PR, and a clean accessibility check.
- Anything deferred has a GitHub issue.
- Run the `code-review` and `security-review` skills on the diff (and `ui-review` for UI) and fix what they find.

## Tools available to Claude here

- `.mcp.json` registers the official Svelte MCP server (docs and `svelte-autofixer`; run the autofixer on every
  component you write until it is clean) and the Tauri MCP server (screenshots, DOM and IPC of the running app).
- The Tauri MCP server needs the app started with `just dev-inspect` (`pnpm dev:inspect`): a debug build with the
  opt-in `devtools` feature, whose unauthenticated bridge listens on 127.0.0.1 only and never ships in releases.
- Project skills live in `.claude/skills/`.
