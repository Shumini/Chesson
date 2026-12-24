# ADR 0009: A 3-day release age for every ecosystem, audits on all dependencies, CycloneDX SBOMs

Date: 2026-12-20. Status: accepted.

## Context

NFR-SEC-05 asks for cargo-deny and pnpm audit to pass, a dependency cooldown, a CycloneDX SBOM with each release,
and no known critical vulnerability at release. Before this decision, cargo-deny ran in CI, pnpm refused npm
versions younger than 3 days, and Dependabot waited 3 days before bumping an action. Nothing held crates to the same
age, npm advisories went unchecked, and no SBOM existed.

Three facts shaped the choices:

- Rust 1.100 (November 2026) stabilised `registry.global-min-publish-age`. Cargo now skips versions younger than
  the limit whenever it resolves, as pnpm does. Versions already in a lockfile stay.
- Both resolvers can be told to ignore their limit, and a lockfile can come from anywhere. Neither checks the
  versions a lockfile already holds.
- pnpm 12 builds CycloneDX SBOMs itself (`pnpm sbom`). cargo-cyclonedx is the CycloneDX project's own Cargo tool.

## Decision

- **One release age, 3 days, in each tool's own setting:** `minimumReleaseAge` for pnpm,
  `global-min-publish-age` for Cargo, `cooldown` for Dependabot. Developers and agents meet the rule where they
  resolve, with no wrapper.
- **A CI check on what a change adds.** `tools/supply-chain` (`pnpm deps:age`) compares both lockfiles with the
  base commit and looks up each added version's publish time. It reads the limits from the tool settings above, so
  there is one source of truth, and takes the higher of the base's and the change's. Exceptions are exact
  versions, each with a reason, in pnpm's `minimumReleaseAgeExclude` or in `[workspace.metadata.release-age]` in
  `Cargo.toml`. New npm packages from a tarball or git, which no release age covers, are refused.
- **Advisories fail at any severity, in runtime and build dependencies alike,** for both ecosystems. Build tools
  run on the machines that sign releases, so they count. An unfixable advisory is ignored by ID with an issue.
- **SBOMs in CycloneDX 1.6 JSON:** one per desktop release target from cargo-cyclonedx, one for the UI from
  `pnpm sbom --prod`. CI builds them on every change, so a broken SBOM shows up before a release.
- **The UI's `dependencies` are what ships.** Packages bundled into the UI moved out of `devDependencies`, so the
  production SBOM and the licence check cover them.

## Consequences

- A security fix younger than 3 days needs an explicit exception in a reviewed file.
- CI depends on the crates.io index, the npm registry and the advisory databases. An outage there fails the
  supply-chain job, which is the safe direction.
- The UI SBOM lists the build tools SvelteKit depends on as well as the bundled code, so it is a superset of what
  ships. The licence check (#22) confirms that every bundled package is in it.
- The release workflow attaches the desktop SBOMs to each release (ADR 0011). Those for Android and iOS come with
  their first store releases (#57).
