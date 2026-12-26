# ADR 0037: Each installer is built on its own kind of computer, and opened there once

Date: 2026-12-26. Status: accepted.

## Context

CI built installers for Linux and Windows on x64 and for macOS on Apple Silicon. NFR-FLEX-01 also asks for Windows and
Linux on ARM64, Macs with Intel processors, and Linux from Ubuntu 22.04 and Fedora 40 on
([#56](https://github.com/Shumini/Chesson/issues/56)). Nothing showed that an app opens once it is installed.

## Decision

- **No cross-compiling between systems.** GitHub has free computers for public repositories with each system and
  processor that we need, except Macs with Intel processors. The tools that pack the app run there as they are meant to.
- **One Mac app for both processors.** Xcode builds for both on either, and Tauri puts the two together. A player has one
  file to choose, and it is what NFR-FLEX-03 asks for. It is bigger only by the program, because Stockfish comes for both
  processors in one file anyway.
- **Linux in a container of Ubuntu 22.04.** A program runs on the glibc that it was built with and on newer ones. GitHub
  retires its own computers with Ubuntu 22.04 in 2027, while the container stays. Programs built there run on Fedora 40
  too, which has a newer glibc.
- **The formats are listed** in `tauri.conf.json`: NSIS, MSI, DMG, AppImage, deb and rpm. Tauri's "all" gets new ones with
  its updates, which nobody here has tried. The app itself is on the list because the DMG and the updates are made
  from it.
- **The AppImage carries GStreamer's plugins.** WebKitGTK plays sounds through them, and a system without them would
  stay silent. This makes it 13 MB bigger.
- **The Mac app is signed "ad hoc"**, which is a signature without a name. Apple Silicon starts no program without one.
  macOS still warns when it opens the app. The real signature is part of
  [#6](https://github.com/Shumini/Chesson/issues/6).
- **Every installer is tried.** After the build, CI installs the app from the installer, opens it, waits until the window
  shows its page and the library is there, takes a picture of the screen, and removes the app. The MSI is only unpacked,
  because it holds the same files as the other Windows installer. The rpm is tried on Fedora 40.

## Alternatives

- **Cross-compiling everything on Linux** would be faster. Tauri calls it a last resort for Windows, and it can't make
  an MSI or a Mac app.
- **One Mac app for each processor** would be smaller, but many people don't know which processor they have.
- **Only an AppImage for Linux.** It runs nearly everywhere, but it can't put itself into the system's menu, and
  NFR-FLEX-03 asks for all three.

## Consequences

- A pull request builds five sets of installers. The ARM computers keep no cache, because a repository gets 10 GB for all
  of them, so they need the longest.
- The Intel half of the Mac app is opened on Apple Silicon through Rosetta. A real Mac with an Intel processor is on the
  list for the beta testers.
- The programs that pack an AppImage are downloaded by Tauri without comparing a checksum:
  [#166](https://github.com/Shumini/Chesson/issues/166).
