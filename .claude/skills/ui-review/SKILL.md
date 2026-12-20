---
name: ui-review
description: Review a UI change against Chesson's design rules before asking for human review. Use on every pull request that changes apps/ui.
---
# UI review

1. Build and open the affected stories (Storybook) or the app (`pnpm dev`, or the Tauri MCP server for the real window).
2. Screenshot each changed screen in light, dark and high-contrast, at 960 x 640 and at a large window size.
3. Check the acceptance criteria of every requirement the pull request cites, and of the visual and interaction
   rules in section 4.18 (`FR-UI-*`) and board accessibility in section 4.17 (`FR-ACC-*`) of
   `docs/requirements/requirements.md`.
4. Check, and fix anything that fails:
   - Hierarchy: one primary action; the board (when present) is the largest element; headings step down clearly.
   - Spacing: only token values; space inside a group smaller than between groups; aligned edges.
   - Type: at most three sizes on the screen; tabular numbers for evals, clocks and ratings.
   - Colour: semantic tokens only; contrast 4.5:1 for text, 3:1 for controls; never colour alone for meaning.
   - States: hover, focus-visible, disabled, loading, empty and error look intentional.
   - Keyboard: tab order follows reading order; everything works without a mouse.
   - Motion: respects reduced motion.
5. Run the design-critique and accessibility-review skills on the screenshots.
6. Attach the screenshots to the pull request description.
