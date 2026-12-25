---
requirements: [NFR-SEC-05]
---

# Release drafts

A version tag now builds a complete draft release: the desktop installers for Linux, Windows and macOS, the
CycloneDX SBOMs and a `SHA256SUMS` file. The maintainer checks the draft on GitHub and publishes it by hand. This
finishes the last acceptance criterion of NFR-SEC-05, "a CycloneDX SBOM ships with each release", which the
supply-chain slice left to [#6](https://github.com/Shumini/Chesson/issues/6). Signing and automatic updates stay
in #6, because they need the maintainer's accounts and keys.

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| NFR-SEC-05 | A CycloneDX SBOM ships with each release | The `Release files and checksums` job, which fails unless the release holds the SBOMs and every installer |
| NFR-SEC-05 | (Same criterion) The SBOMs and installers belong to the version the tag names | `tools/supply-chain/test/release-version.test.ts`; the `Version` job |
| NFR-SEC-05 | No known critical vulnerability at release | The release runs CI's `cargo-deny` and `pnpm audit` steps again on the tagged commit, before the draft |

## How a release is made

1. **Set the version.** The maintainer sets the same `major.minor.patch` version in `apps/desktop/tauri.conf.json`,
   the `[workspace.package]` table of `Cargo.toml` and `apps/ui/package.json`, and merges that to `main`.
2. **Push the tag.** The tag is `v` followed by the version, such as `v0.2.0`, on a commit on `main`.
3. **The workflow checks and builds.** `.github/workflows/release.yml` checks the tag, then runs the whole CI
   workflow on the tagged commit. CI's installers and SBOMs from that run become the release files, with their
   checksums.
4. **The maintainer publishes.** The workflow creates a draft release with every file and generated notes. The
   maintainer reads the draft and publishes it.

## What the workflow checks

- **Version.** `pnpm release:version --tag <tag>` fails unless the three version fields are the same
  `major.minor.patch` version and the tag names it. It also fails if `apps/desktop/Cargo.toml` stops taking its
  version from the workspace.
- **Tag on main.** A tag on a commit outside `main` fails. A release is always a commit that was reviewed and
  merged.
- **Every CI check, again.** The release calls `ci.yml` itself, so the tests, the lints, cargo-deny and
  `pnpm audit` run again on the tagged commit. An advisory published after the merge stops the release.
- **No caches.** The release's run of CI builds the installers and SBOMs without restoring or saving a cache, so
  nothing another run stored can reach a release file.
- **Every kind of file.** Each system's build must produce its kinds of installer: `.deb`, `.rpm` and `.AppImage`
  on Linux, `.msi` and `.exe` on Windows, `.dmg` on macOS. The release must also hold the SBOMs. Two files with the
  same name fail the run, so nothing is overwritten.
- **Write access.** Only the job that creates the draft can write, and it runs only for a pushed tag. Pushing a tag
  takes write access to the repository.

## One build for CI and releases

The release does not build anything itself. It runs `ci.yml` as a reusable workflow, and takes the installers and
SBOMs that run produced. A release is therefore built exactly as CI builds every pull request, and the two cannot
drift apart.

## Dry runs

A pull request that changes `release.yml` or the version check runs the release workflow without the draft. A
manual run from the Actions tab does the same. The `release` artifact then holds every file the draft would get,
with their checksums.

A pull request that changes only `ci.yml` does not run the release, because the release calls the whole CI again
and every change to CI would build the full matrix twice. The release still depends on CI: on the `release` input,
on the `installers-<system>` and `sbom` artifacts, and on the installer kinds CI collects. So
`tools/supply-chain/test/release-workflow.test.ts` reads both workflows and checks those on every pull request. A
CI change that reshapes the bundle or SBOM jobs beyond that deserves a manual run of the release workflow on its
branch before it merges.

## Edge cases

- **The tag moved during the run.** The files are built from the commit the tag named when the run started. The
  draft job fails if the tag names another commit by then. Push the tag again to build the new commit.
- **A release for the tag already exists.** GitHub accepts several drafts for one tag, so the draft job looks
  first and fails if it finds one. Delete the old draft, then re-run the workflow.
- **A failed check or build.** No draft is created, because the draft job needs every CI job.
- **A pre-release version.** `0.2.0-beta.1` and the like fail the version check. Windows installers (MSI) take
  only a number after the `-`, and Debian packages read the `-` as a package revision. The beta channel
  (FR-LIC-05) picks a version scheme that both accept: [#6](https://github.com/Shumini/Chesson/issues/6).
- **A version without a tag.** A manual run checks that the version fields agree, and does not draft anything.

## Out of scope

- Signing (Authenticode, Developer ID and notarisation, GPG for Linux packages), the updater's signed
  `latest.json` and the beta channel: [#6](https://github.com/Shumini/Chesson/issues/6). They need accounts and
  keys that only the maintainer can hold. NFR-SEC-04 and FR-LIC-05 are Phase 1 requirements.
- Windows and Linux on ARM64, an Intel or universal macOS build, and Linux builds that run on Ubuntu 22.04. These
  NFR-FLEX-01 targets are Phase 1 work: [#56](https://github.com/Shumini/Chesson/issues/56).
- SBOMs for the Android and iOS apps, which have no release until Phase 4:
  [#57](https://github.com/Shumini/Chesson/issues/57).
- Locking the product name and bundle identifier before the first public release:
  [#28](https://github.com/Shumini/Chesson/issues/28).

## Plan

`.github/workflows/release.yml` (new). In `ci.yml`: a `workflow_call` trigger with a `release` input that turns
the caches off, a concurrency group per calling workflow, and a step that collects each system's installers into
the `installers-<system>` artifact. `tools/supply-chain/src/release-version.ts`, its CLI and its tests, and
`tools/supply-chain/test/release-workflow.test.ts` for what the release takes from CI. The
decision is recorded in ADR 0011.
