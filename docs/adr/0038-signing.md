# ADR 0038: Releases are signed after the build, in jobs that run nothing else

Date: 2026-12-26. Status: accepted. Completes [ADR 0011](0011-release-drafts.md) and
[ADR 0036](0036-automatic-updates.md).

## Context

NFR-SEC-04 asks for Developer ID and notarisation on macOS, GPG for Linux, Authenticode on Windows, and signed updates.
The accounts and keys belong to the project owner and don't exist yet, so everything has to work without them and
start to sign when they are there. Tauri can sign while it builds, if the keys are in the environment of the build.

## Decision

- **Building and signing are separate jobs.** A build runs scripts and macros of hundreds of packages, and each could read
  its environment. So `ci.yml` never has a secret. The jobs that sign take the finished files, and get the secrets only
  for a tag, from the GitHub environment `release`, which the project owner approves each time.
- **The Mac app is signed again with Apple's tools:** `codesign` from the inside out, `notarytool`, `stapler`. Its disk
  image is opened, gets the signed app, and is packed and signed again.
- **Updates are signed by a small tool of our own,** `chesson-release`, in the format of Tauri's updater. It names the
  version in the signature, writes `update.json`, and then checks every package with the code of the app and the public
  key of the configuration.
- **GPG signs the rpm packages and the list of checksums.** Debian's tools check the signature of an archive of packages,
  not of a single file, and we have no such archive.
- **Offering an update is a step of its own,** by hand, after the release is published. It copies `update.json` to the
  channel, after it downloaded and checked everything as a player's copy would.
- **What has no key stays unsigned with a warning.** So the first beta can go out before every account is there (Q-19).
- **Signing is tried without the keys.** A pull request that changes it signs with keys that are thrown away, and an
  installed app updates itself from one version to the next on Windows, macOS and Linux (`updates.yml`).

## Alternatives

- **Tauri signs during the build:** less to write, but the secrets would be where every dependency runs.
- **`tauri signer sign` instead of our own tool:** it needs all of Tauri's program beside the key, knows nothing of the
  channels, and wouldn't tell that the app refuses a package.
- **Sigstore, or GitHub's attestations:** they show where a file was built, but no system asks for them when it
  installs a file. They can be added later.

## Consequences

- A release takes one more Mac job, and waits for the project owner's approval of the environment.
- Windows installers can't be changed after their signature for updates is made. Signing them with SignPath goes between
  the two, in the job `files`.
- New dependency outside the app: `minisign`, which was already used by the tests of the updates.
