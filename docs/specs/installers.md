---
requirements: [NFR-FLEX-01, NFR-FLEX-02, NFR-FLEX-03]
---

# Installers for every system

The app can be installed on every desktop system that it promises to support. How they are built and why:
[ADR 0037](../adr/0037-installers-for-every-system.md). How they get into a release:
[release-drafts.md](release-drafts.md).

## Which file is for whom

| System | File | Installs |
| --- | --- | --- |
| Windows 10 22H2 and 11, x64 | `Chesson_<version>_x64-setup.exe` | For one user, without an administrator |
| Windows 11 on ARM | `Chesson_<version>_arm64-setup.exe` | For one user, without an administrator |
| Windows, for administrators who manage many computers | `Chesson_<version>_x64_en-US.msi`, `_arm64_en-US.msi` | For all users, with an administrator |
| macOS 13.3 or later, Apple Silicon and Intel | `Chesson_<version>_universal.dmg` | By dragging it into Applications |
| Linux with glibc 2.35 or later, x64 and ARM64 | `Chesson_<version>_amd64.AppImage`, `_aarch64.AppImage` | Nothing: it is one file that runs |
| Ubuntu 22.04 and Debian 12 or later | `Chesson_<version>_amd64.deb`, `_arm64.deb` | For all users, with an administrator |
| Fedora 40 or later | `Chesson-<version>-1.x86_64.rpm`, `.aarch64.rpm` | For all users, with an administrator |

Every system has a way without an administrator: the setup on Windows, the user's own Applications folder on macOS, and
the AppImage on Linux.

`Chesson_<version>_universal.app.tar.gz` is in a release too. Nobody downloads it by hand: installed Macs update
themselves with it.

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| NFR-FLEX-01 | The app opens on each system and processor | The jobs `Bundle` and `Open the rpm on Fedora`, through `tools/installers` |
| NFR-FLEX-02 | It installs for one user without an administrator; removing it keeps the user's data | `tools/installers/src/try-cli.ts` on Windows; for Linux packages the second half |
| NFR-FLEX-03 | NSIS and MSI, a universal DMG, AppImage, deb and rpm | `tools/supply-chain/test/release-workflow.test.ts`, and the job `Release files and checksums`, which wants each one |

On Windows, the uninstaller asks whether to delete the player's data too, and doesn't unless the player says so. On the
other systems the data stays; the app itself can delete it (FR-DAT-06).

## Building them by hand

`pnpm build` makes the installers for the computer that it runs on. For the Mac app for both processors:
`rustup target add x86_64-apple-darwin aarch64-apple-darwin`, then `pnpm build --target universal-apple-darwin`. Other
options go to `tauri build`, such as `--bundles deb`.

`tools/installers/src/try-cli.ts` installs, opens and removes the app. It refuses to run outside CI, because it would do
that to the player's own copy.

## Out of scope

- Signatures and notarisation: [#6](https://github.com/Shumini/Chesson/issues/6).
- Flatpak, after version 1 (NFR-FLEX-03).
- What the app says on a system that is too old (NFR-FLEX-04), the next part of this slice.
