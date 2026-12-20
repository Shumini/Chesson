---
name: implement-requirement
description: Build a feature slice from the requirements baseline. Use before writing code for any feature or behaviour change, so the work cites its requirement IDs and its tests prove the acceptance criteria.
---
# Implement a requirement

The slice loop from section 3.3 of `docs/requirements/requirements.md`. `docs/requirements/README.md` has the details.

1. **Find the requirements.** Search `docs/requirements/requirements.md` for the IDs the work implements or affects
   (`grep -n 'FR-IMP-' docs/requirements/requirements.md`). Read each row's acceptance criteria, its phase and the
   user flow in section 7. Stop and ask if the work needs a requirement that does not exist or contradicts one:
   change the baseline first under section 3.6, never build around it.
2. **Write the spec.** Copy `docs/specs/_template.md` to `docs/specs/<slice>.md`, list the IDs in the front matter,
   and fill the table: each acceptance criterion this slice meets and the test that will prove it. One page.
3. **Build test-first.** For each criterion marked **T**, write the failing test, tagged with a comment directly
   above it: `// Verifies: FR-IMP-07` (`<!-- Verifies: ... -->` above a Storybook story, `# Verifies:` above a CI
   step). Then write the code. Use `add-ipc-command` and `add-ui-component` for those parts.
4. **Check.** `pnpm req:check` and `just check`. Run `pnpm req:report --phase <n>` and confirm each ID shows the
   new tests.
5. **Open the pull request** with the template: the IDs under Requirements, marked implements or affects; under
   Acceptance criteria covered, each criterion met and its test, and what is left with its issue (`defer-work`).
   CI runs `req:check-pr` on the description.
