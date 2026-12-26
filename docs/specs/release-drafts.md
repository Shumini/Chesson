---
requirements: [NFR-SEC-04, NFR-SEC-05, FR-LIC-05]
---

# Releases: drafts, signing and offering updates

A version tag builds a complete draft release: the installers for every desktop system, signed, with the CycloneDX
SBOMs and a list of checksums. The maintainer checks the draft on GitHub and publishes it by hand. Later, by hand
too, the maintainer offers it to those who have the app already. Decisions:
[ADR 0011](../adr/0011-release-drafts.md) and [ADR 0038](../adr/0038-signing.md).

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| NFR-SEC-05 | A CycloneDX SBOM ships with each release | The `Release files and checksums` job, which fails unless the release holds the SBOMs and every installer |
| NFR-SEC-05 | (Same criterion) The SBOMs and installers belong to the version the tag names | `tools/supply-chain/test/release-version.test.ts`; the `Version` job |
| NFR-SEC-04 | macOS Developer ID with notarisation, GPG-signed Linux packages and checksums, signed updates | `sign-mac.sh` and `sign-release.sh` in `tools/installers` check every signature that they make. A pull request that changes them runs them with keys that are thrown away |
| FR-LIC-05 | Copies of the app take what a release offers them | `crates/release/src/updates.rs`; `Offer an update` checks it again before players get it |
| NFR-SEC-05 | No known critical vulnerability at release | The release runs CI's `cargo-deny` and `pnpm audit` steps again on the tagged commit, before the draft |

## How a release is made

1. **Set the version.** The maintainer sets the same `major.minor.patch` version in `apps/desktop/tauri.conf.json`,
   the `[workspace.package]` table of `Cargo.toml` and `apps/ui/package.json`, and merges that to `main`.
2. **Push the tag.** The tag is `v` followed by the version, such as `v0.2.0`, on a commit on `main`.
3. **The workflow checks and builds.** `.github/workflows/release.yml` checks the tag, then runs the whole CI
   workflow on the tagged commit. CI's installers and SBOMs from that run become the release files, with their
   checksums. At the same time the parsers get [random input](fuzzing.md) for two hours, which the draft waits for.
4. **The workflow signs.** Two jobs sign the Mac app, the Linux packages, the updates and the checksums.
5. **The maintainer publishes.** The workflow creates a draft release with every file and generated notes. The
   maintainer reads the draft and publishes it. Before version 1 GitHub shows it as a pre-release.
6. **The maintainer offers it as an update.** In the Actions tab, `Offer an update` takes the version and a channel,
   `beta` or `stable`. Installed copies download it within a day. When a beta has proved itself, the same run with
   `stable` gives it to everybody.

To take a version back, offer the one before it on the same channel. Copies that have the bad one waiting delete it;
those that installed it stay on it until there is a newer one.

## Signing

| What | How | Secrets, in the environment `release` |
| --- | --- | --- |
| Mac app and disk image | Developer ID, hardened runtime, notarised by Apple, with Apple's answer stapled to both | `APPLE_CERTIFICATE` (the .p12 file in base64), `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_API_ISSUER`, `APPLE_API_KEY` (its ID), `APPLE_API_KEY_FILE` (the text of the .p8 file) |
| Packages that update the app | minisign, as Tauri's updater wants it | `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. The public half goes in `plugins.updater.pubkey` in `tauri.conf.json` |
| rpm packages and `SHA256SUMS` | GPG, with a key for this alone. The deb packages and the AppImages are covered by the checksums, because their systems check no signature in a single file | `GPG_PRIVATE_KEY`, `GPG_PASSPHRASE` |
| Windows installers | Not yet: Q-19 lets the first beta go out unsigned | |

Whatever has no secret stays unsigned, and the run says so in a warning. A public key for updates without the private
one, or the other way round, stops the release.

Making the keys, on the maintainer's own computer:

1. Updates: `pnpm tauri signer generate -w chesson-updates.key`, with a password. Keep a copy of the file and the
   password offline (NFR-SEC-04): without them, installed copies can never be updated again.
2. GPG: `gpg --quick-generate-key "<name of the app> releases" rsa4096 sign never`, then
   `gpg --armor --export-secret-keys "<name of the app> releases"`. Put the fingerprint in `SECURITY.md`.
3. In the repository's settings: the environment `release`, with the maintainer as reviewer and only `main` and tags
   `v*` allowed, and a rule that lets only the maintainer create tags `v*`.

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
- **Every kind of file.** The release must hold exactly one installer of each kind for each kind of processor
  ([installers.md](installers.md)), and an SBOM for each. Two files with the same name fail the run, so nothing is
  overwritten.
- **Secrets apart from builds.** The jobs that build run the code of every dependency, so they get no secret. The two that
  sign only run Apple's and GPG's programs, two scripts, and our small tool `chesson-release`.
- **Updates that work.** `chesson-release` checks each package with the code and the key of the app itself, and fails if
  one is missing for any system.
- **Write access.** Only the job that creates the draft can write, and it runs only for a pushed tag. Pushing a tag
  takes write access to the repository.

## One build for CI and releases

The release does not build anything itself. It runs `ci.yml` as a reusable workflow, and takes the installers and
SBOMs that run produced. A release is therefore built exactly as CI builds every pull request, and the two cannot
drift apart.

## Dry runs

A pull request that changes `release.yml`, a script that signs or the version check runs the release workflow without the draft. A
manual run from the Actions tab does the same. The `release` artifact then holds every file the draft would get,
with their checksums.

A pull request that changes only `ci.yml` does not run the release, because the release calls the whole CI again
and every change to CI would build the full matrix twice. The release still depends on CI: on the `release` input,
on the `installers-<system>-<processor>` and `sbom` artifacts, and on the installer kinds CI collects. So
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
  only a number after the `-`, and Debian packages read the `-` as a package revision. A beta has a plain version
  too ([ADR 0036](../adr/0036-automatic-updates.md)).
- **A version without a tag.** A manual run checks that the version fields agree, and does not draft anything.

## Out of scope

- Signing for Windows, which needs an account with SignPath: [#6](https://github.com/Shumini/Chesson/issues/6).
- SBOMs for the Android and iOS apps, which have no release until Phase 3:
  [#57](https://github.com/Shumini/Chesson/issues/57).
- Locking the product name and bundle identifier before the first public release:
  [#28](https://github.com/Shumini/Chesson/issues/28).

## Plan

`.github/workflows/release.yml` (new). In `ci.yml`: a `workflow_call` trigger with a `release` input that turns
the caches off, a concurrency group per calling workflow, and a step that collects each system's installers into
the `installers-<system>-<processor>` artifact. `tools/supply-chain/src/release-version.ts`, its CLI and its tests, and
`tools/supply-chain/test/release-workflow.test.ts` for what the release takes from CI. The
decision is recorded in ADR 0011.
