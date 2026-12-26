# Installing Chesson

For everyone who tries a test version. All files are on the
[releases page](https://github.com/Shumini/Chesson/releases). Take nothing from anywhere else.
[Is this download real?](../SECURITY.md#is-this-download-real) says how to check a file.

Your games and training stay on your computer. Until the first full release, an update can begin with an empty library.
Chesson keeps a copy of the old one, but the new version can't read it: import your games again, or fetch them from
Chess.com and Lichess.

## Windows 10 (22H2) and 11

1. Download the file that ends in `_x64-setup.exe`. If your computer has an ARM processor, such as a Snapdragon, take
   `_arm64-setup.exe`. Settings > System > About says which one it is.
2. Open it. You need no administrator.
3. The first test versions aren't signed, so Windows may say "Windows protected your PC". Compare the checksum of the
   file first, as in the link above. Then choose **More info** and **Run anyway**.

If your computer has Smart App Control turned on, Windows may refuse to run an unsigned app, and there is no way around
it for a single app. Please wait for a signed version then, and leave Smart App Control on.

Remove it in Settings > Apps. Windows asks whether to delete your data too.

## macOS 13.3 or later

1. Download the file that ends in `_universal.dmg`. It is the same for Apple and Intel processors.
2. Open it and drag Chesson into Applications.
3. Open Chesson from Applications.

If macOS says that it can't check the app, that version isn't notarised. Open System Settings > Privacy & Security,
scroll down and choose **Open Anyway**. Do this only for a file from the releases page whose checksum is right.

Remove it by dragging it to the Trash.

## Linux

| You have | File | How |
| --- | --- | --- |
| Any system with glibc 2.35 or later, such as Ubuntu 22.04 | `_amd64.AppImage` | `chmod +x Chesson_*.AppImage`, then open it |
| Ubuntu 22.04, Debian 12 or later | `_amd64.deb` | `sudo apt install ./Chesson_*.deb` |
| Fedora 40 or later | `.x86_64.rpm` | `sudo dnf install ./Chesson-*.rpm` |

For an ARM processor take `_aarch64.AppImage`, `_arm64.deb` or `.aarch64.rpm`. The AppImage has everything in it and
updates itself without a password, so take it if you aren't sure. If it says that it needs FUSE, install `libfuse2`
(`libfuse2t64` on Ubuntu 24.04), or start it with `--appimage-extract-and-run`.

## Updates

Chesson looks for updates once a day and installs them when it starts the next time. Settings > About Chesson has the
switch for that, and the choice between beta and stable versions.

## When something goes wrong

Open **Help** and choose **Report a problem**. It shows what is in the report, and sends nothing. Save it and attach it to
[a new issue](https://github.com/Shumini/Chesson/issues/new), with what you did and what you expected.

If you want to help more, the [beta test list](beta-test.md) has what we can't try ourselves.
