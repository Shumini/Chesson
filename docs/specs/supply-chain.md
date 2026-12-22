---
requirements: [NFR-SEC-05]
---

# Supply-chain checks

cargo-deny already checked Rust licences and advisories, and pnpm already refused npm versions younger than 3 days.
This slice adds the missing parts of NFR-SEC-05: npm advisories in CI, the same 3-day release age for crates, a CI
check on every version a change adds to a lockfile, and CycloneDX SBOMs. It closes
[#21](https://github.com/Shumini/Chesson/issues/21). ADR 0009 records the decisions.

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| NFR-SEC-05 | cargo-deny and pnpm audit pass | The `cargo-deny` and `pnpm audit` steps of the `Licences and advisories` CI job |
| NFR-SEC-05 | Dependency cooldown enforced | `tools/supply-chain/test/release-age.test.ts`; the `Added dependency versions` step |
| NFR-SEC-05 | A CycloneDX SBOM ships with each release | The `SBOMs (CycloneDX)` job builds them on every change; the release workflow attaches them (`docs/specs/release-drafts.md`) |
| NFR-SEC-05 | No known critical vulnerability at release | Both advisory checks fail on any advisory, whatever its severity |

## Rules

- **Release age.** A dependency version enters a lockfile only once it is 3 days old. pnpm (`minimumReleaseAge`
  in `pnpm-workspace.yaml`) and Cargo (`registry.global-min-publish-age` in `.cargo/config.toml`, stable since
  Rust 1.100) skip younger versions when they resolve. Dependabot waits 3 days before it bumps an action.
- **Release age in CI.** On a pull request, `pnpm deps:age --base <base commit>` lists the crates.io and npm
  versions that `Cargo.lock` and `pnpm-lock.yaml` gained, and fails on any younger than the limit. It looks up
  publish times in the crates.io sparse index and the npm registry. The limit is the higher of the base commit's
  and the change's, so a change cannot lower it for itself; the change's own exclusions apply.
- **Registry packages only.** The same check fails on a new npm package from a tarball URL or a git repository,
  which no release age covers. cargo-deny already refuses crates from unknown registries and git.
- **Advisories.** `cargo deny check` and `pnpm audit` fail on any known advisory, in runtime and build
  dependencies alike. `pnpm audit signatures` checks every npm package against its registry signature.
- **Licences.** `deny.toml` also allows the current SPDX names `GPL-3.0-only` and `LGPL-3.0-only`.
- **Pins.** `cn`, a young pre-1.0 package every UI component uses, is pinned to an exact version.
- **What ships.** Code that ends up in the UI bundle is a `dependency` of `apps/ui`; build and test tools are
  `devDependencies`. `svelte`, `@sveltejs/kit` and `tailwindcss` moved to `dependencies` for this reason.

## SBOMs

The `SBOMs (CycloneDX)` CI job builds four CycloneDX 1.6 JSON files and uploads them as the `sbom` artifact. It runs
on every change, and the release workflow runs it again on the tagged commit and attaches the files to the release
(`docs/specs/release-drafts.md`):

| File | Content | Tool |
| --- | --- | --- |
| `chesson-desktop_<target>.cdx.json` | The desktop app and every crate it builds with, for `x86_64-unknown-linux-gnu`, `x86_64-pc-windows-msvc` and `aarch64-apple-darwin` | cargo-cyclonedx 0.5.10 |
| `chesson-ui.cdx.json` | The UI's production dependencies, with the tools SvelteKit pulls in at build time | `pnpm sbom` |

`SOURCE_DATE_EPOCH` is the commit time, so the timestamps match the commit.

## Exceptions

An exception names one version or advisory, says why in a comment beside it, and goes once it is no longer needed.

- **A security fix younger than 3 days.** For npm, add `name@version` to `minimumReleaseAgeExclude` in
  `pnpm-workspace.yaml`. For a crate, add it to `exclude` in `[workspace.metadata.release-age]` in `Cargo.toml`,
  and resolve it with `CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow cargo update -p <name> --precise <version>`.
- **Exact versions only.** `pnpm deps:age` fails on any exclusion that is not one exact version, in either file.
  pnpm itself accepts a bare name or a scope such as `@scope/*`, but either would let every later version in
  early, so the check refuses them.
- **An advisory with no fix yet.** For a crate, add its ID to `[advisories] ignore` in `deny.toml`. For npm, add
  `--ignore <GHSA ID>` to the `pnpm audit` step. Either way, open an issue that tracks the fix.

## Out of scope

- SBOMs for the Android and iOS apps, which have no release until Phase 3: #57.
- Checking that every package in the built UI bundle is a production dependency: the licence check
  (`docs/specs/licences.md`).
