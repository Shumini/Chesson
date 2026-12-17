# ADR 0003: shadcn-svelte on Bits UI, Tailwind tokens, class lint and Storybook

Date: 2026-12-17. Status: accepted.

## Context

Chesson needs accessible dialogs, menus, tooltips, tabs and a command palette, one visual
language in light, dark and high-contrast themes, and guard rails that keep every contributor on
it. The UI runs offline in Tauri's webview under a strict content security policy.

## Decision

- **Components:** shadcn-svelte 1.8 (vega style, Lucide icons), copied into
  `apps/ui/src/lib/components/ui/` and built on Bits UI 2 for behaviour, focus management and
  ARIA. The copied files are our code: we adapt them to the tokens and fix them.
- **Tokens:** `apps/ui/src/app.css` is the only source. Tailwind 4 `@theme` replaces the default
  scales: spacing in 4 px steps (1, 2, 3, 4, 6, 8, 12, 16), six type sizes (12 to 32 px) with
  line heights, weights 400/500/600, Inter Variable bundled through Fontsource, radii 4/8/12 px,
  two shadows, motion 120/200/300 ms ease-out with reduced motion respected. Colours are semantic
  OKLCH variables under shadcn's names plus chess tokens (`move-*`, `eval-*`, `board-*`), defined
  for light, dark (`.dark`) and high contrast (`[data-contrast='more']`, light and dark).
- **Themes** follow the OS: mode-watcher sets `.dark`, a `prefers-contrast: more` hook sets
  `data-contrast`. An in-app setting can come later.
- **Enforcement:** the default palette and the spacing multiplier are removed, so off-scale
  classes are never generated. `eslint-plugin-better-tailwindcss` (ESLint runs only this plugin;
  oxlint stays the main linter) fails on unknown, conflicting, duplicate and deprecated classes,
  arbitrary values and off-scale durations. A Vitest test checks the WCAG contrast of the token
  pairs in every theme (4.5:1 text and 3:1 UI; 7:1 and 4.5:1 in high contrast).
- **Storybook 11** with Svelte CSF shows every component state and the tokens. The Vitest addon
  runs each story in Chromium once per theme with axe; any violation fails CI.

## Alternatives considered

- **Skeleton:** a complete Svelte design system with its own theme format. Restyling it to our
  tokens and auditing its markup would cost more than owning shadcn-svelte's small files, and our
  look would follow its releases.
- **Melt UI directly:** headless builders with full control, but we would write and maintain all
  markup and styles. Bits UI comes from the same ecosystem and shadcn-svelte adds styled,
  accessible defaults on top.
- **Hand-rolled components:** no dependencies, but focus trapping, typeahead, portals and the ARIA
  patterns for dialogs, menus and comboboxes are easy to get wrong and costly to test.

## Consequences

- Component updates come through the shadcn-svelte CLI (`apps/ui/components.json`) and need
  re-adapting to the tokens; the class lint shows what to change.
- A design that needs a new size or colour changes `app.css` in review, never a one-off class.
- Every file under `apps/ui/src` is under the class lint, the board and the analysis page included.
  Board CSS that chessground's unlayered styles force out of Tailwind (`src/lib/board/*.css`) reads
  the `board-*` colour tokens and the type tokens as CSS variables.
- Storybook tests need Chromium: CI installs Playwright's, locally `CHROME_PATH` can point at an
  installed Chrome.
- New runtime libraries are MIT, ISC or Apache-2.0 and Inter is OFL-1.1, all in `THIRD_PARTY.md`.
