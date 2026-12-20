# Contributing

- Open small pull requests; one feature slice each.
- Run `just check` before pushing. CI runs the same steps on Windows, macOS and Linux.
- Commit messages follow Conventional Commits (`feat:`, `fix:`, `docs:`, `refactor:`, `test:`, `chore:`).
- Business logic belongs in a crate under `crates/`, never in Tauri commands or Svelte components.
- Any change to a scoring formula or threshold bumps `SCORING_VERSION` and updates `docs/spec/scoring.md`.
- Significant decisions get an ADR in `docs/adr`.
- By contributing you agree your work is licensed under GPL-3.0-or-later.
