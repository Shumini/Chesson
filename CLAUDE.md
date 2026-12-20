# Chesson: instructions for Claude

Chesson (working name) is a local-first chess improvement app for players rated 800+.
Rust owns all logic; a Tauri 2 shell hosts a Svelte 5 UI. GPL-3.0-or-later.
The master plan is the "Chesson: local-first Rust chess app plan" doc; ADRs in `docs/adr` record decisions.

## Hard rules

- **No co-author or AI attribution lines in commit messages.** No `Co-Authored-By`, no session links.
- **No silent workarounds or temporary hacks.** If something must be deferred, pinned or worked around,
  open a GitHub issue that says why and when it is done, and link it from the code comment. Prefer the proper fix.
- **Business logic lives in `crates/`**, never in Tauri commands (`apps/desktop`) or Svelte components.
  Commands validate input, call a crate, map to a DTO.
- **Every cross-boundary type is generated.** Change a command, then run `just bindings`; never hand-edit
  `apps/ui/src/lib/bindings.ts`.
- **Scoring changes** (formula or threshold) bump `SCORING_VERSION` and update `docs/spec/scoring.md`.
- **UI uses design tokens only.** No arbitrary Tailwind values (`p-[13px]`), no hard-coded colours.
  Spacing, type, colour, radius and motion come from `apps/ui/src/app.css` `@theme`.
- **Accessibility is not optional.** Every interactive element is keyboard-reachable with a visible focus ring;
  the board stays playable by keyboard and announces moves to screen readers.
- **Third-party assets** (pieces, sounds, fonts, icons) must be CC0, OFL, MIT/ISC or GPL-compatible and be
  listed in `THIRD_PARTY.md`.
- **Supply chain:** new npm packages respect pnpm's 3-day `minimumReleaseAge` and `engineStrict`, and a package with
  an install script needs an `allowBuilds` entry in `pnpm-workspace.yaml`; new crates must pass `cargo deny check`.
  GitHub Actions are pinned to a commit SHA with the version in a trailing comment (`@<sha> # v5.1.0`);
  Dependabot (`.github/dependabot.yml`) bumps both.

## Commands

| Task | Command |
| --- | --- |
| Install JS deps | `pnpm install` |
| Run the app | `pnpm dev` |
| Everything CI checks | `just check` |
| Rust only | `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` |
| UI only | `pnpm format:check && pnpm check && pnpm lint && pnpm test` |
| Storybook (components, tokens) | `just storybook` (<http://localhost:6006>) |
| Storybook tests (every story in all four themes, with axe) | `pnpm --filter @chesson/ui test:storybook`; set `CHROME_PATH` to use an installed Chrome |
| Build Storybook | `pnpm --filter @chesson/ui build-storybook` |
| Regenerate TS bindings | `just bindings` |
| Format all | `just fmt` |
| Build installers | `pnpm build` |

While fixing failures, re-run only the failing crate or test file; run the full `just check` before pushing.

## Layout

- `crates/chess-core` rules, FEN, SAN/UCI, PGN, position keys (pure, no I/O)
- `crates/engine` UCI protocol and async engine driver
- `crates/analysis` scoring model (win %, accuracy, labels)
- `crates/store` SQLite storage and migrations
- `apps/desktop` Tauri shell, commands, capabilities, bindings exporter
- `apps/ui` SvelteKit SPA; `src/lib` components, `src/routes` screens

## Conventions

- Rust: edition 2024, `clippy::pedantic`, `unwrap`/`expect` only in tests, errors via `thiserror`, `pub(crate)`
  unless something truly is public API.
- Svelte 5 runes only (`$state`, `$derived`, `$props`, `$effect`); no legacy `export let` or stores for local state.
- Imports inside the UI use `#lib/...` with explicit `.ts`/`.svelte` extensions.
- Conventional Commits (`feat:`, `fix:`, `ci:`, `docs:`, `refactor:`, `test:`, `chore:`), small PRs, one slice each.
- New dependency or significant decision: add or update an ADR.

## Definition of done for a pull request

- `just check` passes locally and CI is green on Windows, macOS and Linux.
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
