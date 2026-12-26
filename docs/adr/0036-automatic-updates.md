# ADR 0036: Updates are downloaded by the app, and installed by Tauri when it starts

Date: 2026-12-26. Status: accepted. Completes what [ADR 0011](0011-release-drafts.md) left open.

## Context

The app has to bring updates in the background, check their signature, install them on restart, and offer a stable and a
beta channel (FR-LIC-05, UF-15). The player can put them off or turn them off, and then nothing is downloaded
(FR-LIC-06). Every request goes through `crates/net`, to hosts that the Network page lists (NFR-SEC-02, FR-DAT-08).
There is no server of our own. Tauri has an updater, which can do all of it with requests of its own, but it installs as
soon as it is told to, from the memory of the running app.

## Decision

- **`crates/updates` (`chesson-updates`) looks for an update, brings it and checks it.** It uses `crates/net`, so offline
  and the list of hosts hold for updates too, and a broken download goes on where it was. The package waits in the folder
  `updates` beside the library.
- **Tauri's updater only installs.** It gets the file and what the channel said about it (`restore_update`), and makes no
  request. No page may call its commands. Each system installs its own way, which is code that we don't want to own.
- **The update is installed when the app starts,** before the window opens and before anything uses the library. Nothing
  is interrupted, and no file is in use. It is tried once: if this version runs again after that, the update is
  deleted, and only the player can try it again.
- **What a channel offers is a file on GitHub,** `stable.json` or `beta.json`, in a release with the fixed tag
  `updates`. It has the form that Tauri's updater reads, with the size of each package. The packages are in the release
  of their version.
- **The signature of a package names its version.** The key is one of minisign's, made with `tauri signer generate`, and
  the public half is `plugins.updater.pubkey` in `tauri.conf.json`. While that is empty, the app doesn't update itself.
- **A beta has a plain version, such as `0.4.0`.** MSI and Debian can't sort anything else. A version is only a beta
  because no more than the beta channel offers it. When it has proved itself, the stable channel offers the same files,
  so what was tested is what everybody gets. Whoever has the beta channel also gets a stable version that is newer.
- **Before version 1 the beta channel is preset,** because there is nothing else.
- **What the player chose is in `updates/updates.json`,** not in the library. It belongs to this copy of the app, must be
  known before the library is opened, and a backup must not change it.
- **deb, rpm and MSI packages wait for the button.** The system asks for a password to install them, which must not
  come up at a start that nobody expects it from. An app that somebody unpacked or built doesn't update itself.

## Alternatives

- Tauri's updater alone: requests past `crates/net`, no pause, and it would install while the player uses the app.
- Our own installing code: the riskiest part, for four systems of packages, with nothing gained.
- `latest.json` at the newest release of GitHub: only one channel, and a release would reach everybody at once.
- Pre-release versions such as `0.4.0-beta.1`: MSI takes only a number after the `-`, Debian sorts `0.4.0-1` above
  `0.4.0`, and the version that was tested would not be the one that is released.
- Installing when the app is closed: a shutdown of the computer would cut it off.

## Consequences

- Somebody who can write to the repository's releases can keep an update back, but can't make the app install anything
  that wasn't signed, nor an old version as a new one. The app never goes back to an older version.
- Taking a version back works: the channel offers an older one, and copies that have it waiting delete it.
- If the private key is lost, installed copies can never be updated again. It needs a backup that isn't online
  (NFR-SEC-04).
- New in the app: `tauri-plugin-updater` and `minisign-verify` (both MIT or Apache-2.0). The updater brings a way to
  send requests along; `deny.toml` keeps everything else from using it.
