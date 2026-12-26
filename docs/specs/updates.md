---
requirements: [FR-LIC-05, FR-LIC-06, FR-DAT-08, NFR-SEC-02, NFR-SEC-04, NFR-SAFE-02, UF-15]
---

# Automatic updates

Part of slice 13 of Phase 1, the public beta ([#6](https://github.com/Shumini/Chesson/issues/6)). A player gets fixes
without doing anything, is never interrupted by them, and can say no.

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| FR-LIC-05 | A tampered update is rejected | `crates/updates/src/updates/tests.rs`: changed on the way, on the disk, with another key, and an old version offered as a new one |
| FR-LIC-05 | Switching to beta receives the next beta build | `crates/updates/src/updates/tests.rs` |
| FR-LIC-05 | What is new is shown | `updates.test.ts`, `updates.stories.svelte`; `pnpm release:version` fails for a version without a text |
| FR-LIC-06 | With updates off, the app never downloads an update | `crates/updates/src/updates/tests.rs`, also in the middle of a download |
| FR-DAT-08, NFR-SEC-02 | Offline nothing is asked for; only listed hosts are contacted | `crates/updates/src/updates/tests.rs`, `crates/net/src/tests.rs` |
| NFR-SEC-04 | Updates are signed | The key in `tauri.conf.json` is read by a test in `updates.rs`. The key itself comes from the project owner |
| UF-15 | Notice with "Restart now", backup of the library, "What's new" once | `backups.e2e.ts` in the real app, `updates.rs`, `crates/backup/src/tests.rs`, `updates.stories.svelte` |

That an installed app really replaces itself is shown on Windows, macOS and Linux by `.github/workflows/updates.yml`. It
builds two versions, signs the second like a release, installs the first and lets it update itself. deb, rpm and MSI need
a password that nobody can type there, so the beta testers try those.

## Flow, screens and states

| Settings > About | Notice |
| --- | --- |
| ![The updates in Settings](../screenshots/settings-updates-light.png) | ![The notice](../screenshots/update-notice-light.png) |

| Refused update, dark | What's new |
| --- | --- |
| ![A refused update](../screenshots/settings-updates-refused-dark.png) | ![What is new](../screenshots/whats-new-light.png) |

1. **Looking.** A moment after the start and then once a day, the app asks which version its channel offers. If that
   fails, it asks again an hour later. Offline it waits for the network.
2. **Downloading.** In the background, going on where it broke off. 1 GB of the disk stays free. A package that isn't
   signed by the makers of the app as that version is deleted, which the log and Settings tell.
3. **The notice.** "Update ready, installs on restart", with **Restart now** and **Later**. It takes no focus, and
   comes once for each version in a run of the app.
4. **Installing.** When the app starts the next time, whether that was the button or not. If the app is open twice, the
   update waits.
5. **After it.** The library is backed up before the new version opens it, as "From before the last update", and
   **What's new** opens once, with everything since the version before. The migration itself keeps its own copy and
   goes back if it fails (FR-DAT-07).

**Settings > About > Updates** has the state, **Look for updates**, **Automatic updates** on or off, the channel, and
**What's new** to read again.

- **Turned off**, nothing is asked for and nothing downloaded, and an update that waited is deleted. The player can still
  look, and gets the version only with **Download**.
- **Another channel** deletes an update that waited, and the app looks again.
- **Not installed.** The app says so, goes on with the version that it has, and doesn't try the same version again by
  itself. The player can, or gets it from GitHub.
- **deb, rpm and MSI** need a password, so only the button installs them.
- **A copy from source, or before there is a key,** says that it doesn't update itself, and links to the versions on GitHub.

## Edge cases

- **A version is taken back.** The channel offers an older one, and whoever has the bad one waiting doesn't get it.
- **The player installs a version themselves.** The backup and "What's new" come all the same.
- **The player goes back to an older version.** It makes no backup, so that the one from before the update stays.
- **The app is opened again while an update is being installed.** The second start waits until that is done.
- **A Mac app that this user may not replace** waits for the button, as deb, rpm and MSI do.
- **A Mac app that was opened through a symbolic link** isn't replaced, because the link could lead elsewhere by then.
  It counts as not installed.
- **The settings can't be read.** Then updates are off, because the player may have turned them off.
- **The clock was wrong.** An update isn't kept back for longer than a day.

## Out of scope

- Making the packages, signing them and offering them on a channel: the next part of this slice.
- Updates of the phone apps, which come from the stores (Phase 4).
- Updates that sync needs (FR-SYN-04), and smaller downloads that only have what changed.

## Plan

`crates/updates` (new), `apps/desktop/src/updates.rs` with a plugin that runs before the window opens, the backup before
an update in `crates/backup`, `apps/ui/src/lib/updates`. The decisions are in
[ADR 0036](../adr/0036-automatic-updates.md).
