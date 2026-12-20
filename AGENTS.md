# Instructions for coding agents

Chesson's instructions for any coding agent live in [CLAUDE.md](CLAUDE.md). Read it in full before changing
anything; every rule there applies to every agent, whatever tool runs it.

The rule most often missed: [docs/requirements/requirements.md](docs/requirements/requirements.md) is the source
of truth for what to build. Every change cites the requirement IDs it implements or affects, in the slice spec
(`docs/specs`), in `Verifies:` comments on the tests that check acceptance criteria, and in the pull request
description. `pnpm req:check` must pass. [docs/requirements/README.md](docs/requirements/README.md) explains how.
