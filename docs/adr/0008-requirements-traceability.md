# ADR 0008: Requirements in the repository, cited by ID and checked in CI

Date: 2026-12-18. Status: accepted.

## Context

The requirements baseline (172 functional and 82 non-functional requirements, 16 user flows) was reviewed and
approved as a document outside the repository. Section 3.3 of the baseline asks for one spec per slice that lists
requirement IDs, and for pull requests that carry those IDs. Section 3.4 asks for a traceability matrix that names
the test behind each requirement. Section 6 says the matrix is generated from spec front matter and test tags.

A document outside the repository cannot be checked by CI. Every builder session starts without the earlier
context, so a rule that lives only in prose is a rule that drifts.

## Decision

- **The baseline lives in `docs/requirements/requirements.md`** and is canonical. It changes only by pull request,
  under section 3.6, with an entry in `docs/requirements/CHANGELOG.md`.
- **Changes cite IDs in four places.** Slice specs in `docs/specs` list them in front matter. Tests carry a
  `Verifies: <ID>` comment. CI steps that check a requirement carry the same comment. Pull request descriptions
  follow `.github/pull_request_template.md`.
- **A small checker in `tools/requirements`** reads the baseline tables and scans tracked files. It is TypeScript
  run by Node 24's type stripping and uses only Node built-ins, so CI runs it without an install. Its own tests run
  with the UI's vitest, typescript and oxlint versions.
- **Two workflows.** `Requirements` runs `req:check` on every push and pull request and writes the traceability
  report to the job summary. `Pull request description` runs `req:check-pr` when a pull request opens, gets new
  commits or has its description edited. They are separate so that a description edit cannot replace a failed
  `req:check` result with a skipped one.
- **Tags claim part of a requirement, not all of it.** The phase gate decides completeness, with
  `pnpm req:report --phase <n> --fail-on-gaps` as its automated part.

## Consequences

- An unknown or withdrawn ID anywhere in the repository fails CI, and so does a pull request description without
  requirement IDs or a reason for having none.
- The baseline checks itself. Duplicate IDs, unknown priorities, phases or verification methods, and area counts
  that disagree with the rows all fail CI.
- The report shows from the first commit which Must requirements have no test. At this ADR, phase 0 has two:
  NFR-FUNC-01 (perft, issue #18) and NFR-LEG-02 (the `THIRD_PARTY.md` check, issue #22).
- Bot pull requests, such as Dependabot's, skip the description check.
- Either check blocks a merge only once the repository's branch rules list it as a required check.
