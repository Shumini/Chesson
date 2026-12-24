# Requirements in this repository

[requirements.md](requirements.md) is the requirements baseline for Chesson: 175 functional requirements
(`FR-<area>-<nn>`), 82 non-functional requirements (`NFR-<quality>-<nn>`) and 16 user flows (`UF-<nn>`). Each
requirement has a priority, a phase, a verification method and acceptance criteria. Every change to the code
cites the IDs it implements or affects, and CI checks that those IDs exist.

## Files

| File | Holds |
| --- | --- |
| [requirements.md](requirements.md) | The baseline. Section 1.2 explains the fields, section 3 the delivery method. |
| [CHANGELOG.md](CHANGELOG.md) | One entry for every change to the baseline. |
| [../specs/](../specs/README.md) | One spec per feature slice, listing the IDs the slice covers. |
| [../../tools/requirements/](../../tools/requirements/src/cli.ts) | The checker and the traceability report. |

## Where a change cites requirement IDs

| Place | How | Checked by |
| --- | --- | --- |
| Slice spec | `requirements: [FR-IMP-06, FR-IMP-07]` in the front matter of `docs/specs/<slice>.md` | `pnpm req:check` |
| Test | A comment that starts with `Verifies:` directly above the test | `pnpm req:check`, `pnpm req:report` |
| CI step | A `# Verifies:` comment above a workflow job or step that checks a requirement | `pnpm req:check`, `pnpm req:report` |
| Code | The ID in a comment where code implements a specific rule, for example a threshold | `pnpm req:check` |
| Pull request | The `Requirements` and `Acceptance criteria covered` sections of the template | `pnpm req:check-pr` |

Example tags, one per language:

```rust
// Verifies: FR-IMP-07
#[test]
fn syntax_error_is_reported_and_later_games_still_parse() {}
```

```ts
// Verifies: NFR-A11Y-02
describe('navigateSquare', () => {});
```

```svelte
<!-- Verifies: NFR-A11Y-01 -->
<Story name="Focus ring" />
```

## What a `Verifies:` tag claims

A tag says that the test checks one or more of the requirement's acceptance criteria. It does not say that the
requirement is complete. A requirement is complete when every acceptance criterion passes. The phase gate in
section 3.3 judges that, with the traceability report as its checklist.

Tag the test whose failure would mean the requirement is broken. Do not tag helpers or tests that only exercise
a requirement on the way to checking something else.

## Changing a requirement

Section 3.6 applies. Edit [requirements.md](requirements.md) in a pull request and add an entry to
[CHANGELOG.md](CHANGELOG.md) in the same pull request.

| Change | Needs | Version |
| --- | --- | --- |
| A Must requirement changes, a feature is added or one is cut | The project owner's approval in the pull request | New version |
| Wording fix, new acceptance criterion, Should or Could change | Review as usual | Same version |
| A requirement is dropped | As for its priority | Its statement starts with "Withdrawn:" and gives the reason |

An ID is never renumbered or reused. The area tables in sections 4 and 5 hold the number of requirements per
area. The checker compares them with the rows, so update the count when adding a requirement.

## Commands

| Command | Does |
| --- | --- |
| `pnpm req:check` | Fails on an unknown or withdrawn ID anywhere in the repository, a spec without IDs, or a fault in the baseline itself (duplicate ID, unknown priority, phase or method, wrong area count). |
| `pnpm req:check-pr --body-file <file>` | Checks a pull request description. In CI it reads the description from the pull request event. |
| `pnpm req:report [--phase <0-4>] [--out <file>] [--fail-on-gaps]` | Prints the traceability report: Must requirements with tagged tests per phase, the tests and specs of each requirement, and the Must requirements up to the phase whose verification is a test (**T**) but that have no tagged test yet. |

## What CI enforces

- **Every push and pull request.** The `Requirements` workflow runs `req:check` and writes the traceability report
  for phase 1, the next gate, to the job summary.
- **Every pull request description.** The `Pull request description` workflow runs `req:check-pr` when a pull
  request opens, gets new commits or has its description edited. Pull requests opened by bots, such as
  Dependabot, are skipped. It is a separate workflow so that a description edit never re-runs or skips the
  `Requirements` check.
- **Phase gates.** Before a gate passes, `pnpm req:report --phase <n> --fail-on-gaps` must pass for that phase.
