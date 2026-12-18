---
name: add-ui-component
description: Create or change a Svelte UI component in apps/ui. Use for any new screen element, so it follows the design system and ships with stories.
---
# Add a UI component

1. Check `apps/ui/src/lib/components/ui/` (shadcn-svelte) first; reuse or compose before writing new markup.
   Add a missing shadcn-svelte component with its CLI rather than hand-writing it.
2. Use Svelte 5 runes and typed `$props()`. Variants through `tailwind-variants`, never string concatenation.
3. Only design tokens: spacing 1, 2, 3, 4, 6, 8, 12, 16 (4 px steps), the six text sizes, semantic colours.
   No arbitrary values; the Tailwind lint fails on them.
4. States: default, hover, focus-visible, active, disabled, loading, empty, error, as applicable.
5. Keyboard and screen reader: real buttons and links, labels on icon buttons, focus ring, `aria-live` for async results.
6. Run the Svelte MCP `svelte-autofixer` on the file until it reports nothing.
7. Write a `*.stories.svelte` file with one story per state, in light and dark. Tag the stories and tests that check
   a requirement's acceptance criteria with `<!-- Verifies: <ID> -->` or `// Verifies: <ID>`.
8. Run `pnpm check && pnpm lint && pnpm test`, `pnpm req:check` and the Storybook tests; then the `ui-review` skill.
