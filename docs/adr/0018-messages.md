# ADR 0018: Texts in message files, with Paraglide

Date: 2026-12-22. Status: accepted.

## Context

No text for the player may be fixed in the code (NFR-I18N-01). Phase 1 is in English, Phase 2 adds French, Spanish and
Arabic (NFR-I18N-02). The master plan chose Paraglide. Arabic has six plural forms, so numbers and plurals must be the
translation's business, not the code's.

## Decision

- **Paraglide** turns `apps/ui/messages/en.json` into typed functions, one per message. A wrong key or a missing value
  is a type error. English is the source.
- The functions are written to `apps/ui/src/lib/paraglide` on every build and are not in the repository. `pnpm install`,
  `pnpm check` and Vite each write them.
- The plugin that reads the message files comes from npm and `pnpm-lock.yaml`, like every other tool. Paraglide's own
  setup loads it from a public server on each build, which the supply-chain policy doesn't allow (ADR 0009).
- Message files use the inlang format: plain text with `{values}`, and variants for plurals.
- A lint rule of our own, `chesson/no-hard-coded-text`, finds text outside the message files. No published rule reads
  Svelte markup and scripts alike.
- For the test with longer texts, a Vite plugin (`.storybook/long-texts.ts`) stretches the words in what Paraglide
  wrote. No made-up language is in the app or among the message files.
- A change of the language loads the page again, which is Paraglide's own way. Names and formats that are set up once
  per page therefore stay simple constants.

## Alternatives

- i18next, FormatJS or `svelte-i18n`: they look messages up by name while the app runs, so mistakes show only then, and
  they ship a parser. Paraglide adds 26 KB to the 942 KB of the built page.
- Messages in Rust: the UI would need a call for every label.

## Consequences

- Paraglide's packages bring about 50 more into the lockfile, among them a WebAssembly compiler. They run only while building.
  Only the written functions and a small part of its runtime ship, under the MIT licence.
- Texts that Rust writes are still English: [#88](https://github.com/Shumini/Chesson/issues/88).
