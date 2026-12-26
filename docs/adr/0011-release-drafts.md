# ADR 0011: Releases are drafted from version tags by a full CI run, and published by hand

Date: 2026-12-22. Status: accepted.

## Context

NFR-SEC-05 asks that a CycloneDX SBOM ships with each release and that no known critical vulnerability is in a
release. CI already built the SBOMs and unsigned installers on every change, but nothing turned a commit into a
release. Signing and automatic updates (NFR-SEC-04, FR-LIC-05) need accounts and keys that only the maintainer can
hold, and they are tracked in #6.

## Decision

- **A version tag starts a release.** The tag is `v` followed by the version, and the three version fields
  (`tauri.conf.json`, `[workspace.package]` in `Cargo.toml`, `apps/ui/package.json`) must agree with it. The
  tagged commit must be on `main`. `pnpm release:version` checks the fields.
- **Plain versions only.** A version is `major.minor.patch`. MSI takes only a number after the `-` and
  Debian reads it as a revision, so a beta has a plain version too ([ADR 0036](0036-automatic-updates.md)).
- **The release runs CI, and ships CI's files.** `release.yml` calls `ci.yml` as a reusable workflow on the tagged
  commit. Every check runs again, cargo-deny and `pnpm audit` included, and the installers and SBOMs come from that
  run. With the `release` input, the jobs that build shipped files use no cache.
- **The workflow drafts, the maintainer publishes.** The release workflow attaches every installer, the SBOMs and
  a `SHA256SUMS` file to a draft release. Publishing is a person's step.
- **Write access in one job.** Only the job that creates the draft has `contents: write`, and it runs only for a
  pushed tag. Pushing a tag takes write access to the repository, which only the maintainer has today. A tag
  ruleset that limits `v*` tags to the maintainer would keep it so if collaborators join.

## Consequences

- A release needs a version bump in three files. The version check fails until they agree.
- A release takes as long as a CI run plus a few minutes.
- Signing plugs into CI's bundle job and the updater's `latest.json` into the draft job, once #6 has the accounts
  and keys. Until then every release is unsigned, and a draft should not be published without the maintainer
  deciding so.
- CI's concurrency group now includes the calling workflow's name, so a release's run of CI never cancels a pull
  request's own run, or the other way round.
- A pull request that changes `release.yml` runs the whole release without the draft, which runs CI twice on it.
  A change to `ci.yml` alone does not; a test reads both workflows and checks the artifacts and installer kinds the
  release takes from CI.
