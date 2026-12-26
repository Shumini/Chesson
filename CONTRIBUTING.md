# Contributing

- You need Node 24 or newer and pnpm 12 (pinned in `package.json`); see the requirements in `README.md`.
- Open small pull requests; one feature slice each.
- Run `just check` before pushing. CI runs the same steps on Windows, macOS and Linux.
  The Storybook tests need Chromium and WebKit: run
  `pnpm --filter @chesson/ui exec playwright install --with-deps chromium webkit` once. Instead of Chromium,
  `CHROME_PATH` can name an installed Chrome.
- Maintainers can start the CI, Mobile and Requirements workflows by hand on any branch: Actions tab, pick the
  workflow, Run workflow. A pull request from a fork runs its checks once a maintainer approves them.
- UI work uses the design tokens and components described in `docs/adr/0003-design-system.md`;
  `just storybook` shows them. New UI gets a story for every state.
- Commit messages follow Conventional Commits (`feat:`, `fix:`, `ci:`, `docs:`, `refactor:`, `test:`, `chore:`).
- Business logic belongs in a crate under `crates/`, never in Tauri commands or Svelte components.
- Any change to a scoring formula or threshold bumps `SCORING_VERSION` and updates `docs/spec/scoring.md`.
- Significant decisions get an ADR in `docs/adr`.
- By contributing you agree your work is licensed under GPL-3.0-or-later with the additional permission in
  [LICENSE-APP-STORE.md](LICENSE-APP-STORE.md), which allows copies in Apple's App Store.
