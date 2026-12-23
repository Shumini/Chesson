# ADR 0021: Stockfish as its developers built it, behind a guard

Date: 2026-12-22. Status: accepted.

## Context

Reviews and Analyze need Stockfish 19 on Windows, macOS and Linux (D-1). It has to be fast on every processor, come from
a source we can name (NFR-LEG-01, NFR-SEC-05), and never outlive the app, however that ends (NFR-COMP-01). The
workspace forbids unsafe code.

## Decision

- **The official programs.** Since version 19 there is one for each system that picks the best code for the processor.
  `tools/engine/stockfish.json` holds the release and the SHA-256 of each archive. `pnpm engine:fetch` checks them.
- **A sidecar.** The installers carry the program beside the app, as `chesson-stockfish`. It is only named in
  `tauri.bundle.conf.json`, which `pnpm build` uses, so checking and testing the code needs no download of 80 MB.
- **A guard.** The app starts itself once more with the engine's path as an argument. This second process opens no
  window. It passes its input on to the engine, and when the input ends it gives the engine a second to quit, then
  ends it. The system closes the app's end of that pipe whenever the app is gone, also after a crash or a forced quit.

## Alternatives

- Building Stockfish ourselves: hours of CI for each system, and slower programs than the developers' profile-guided
  ones.
- Stockfish as a library in the app: a crash in it would take the app down (NFR-REL-02). Phones will need this (C-4).
- A Job Object on Windows, a death signal on Linux and a watchdog on macOS, as planned in
  [#33](https://github.com/Shumini/Chesson/issues/33): three ways with unsafe code or more crates, where the guard is
  one that works the same everywhere. Linux also sends the signal when the thread that started the engine ends.
- Relying on Stockfish to quit when its input ends: it does, but the engines that players add in Phase 2 may not.

## Consequences

- The installers grow by about 80 MB. The engine's network is most of that.
- One more small process runs while the engine does. If something ends the guard itself, the engine's input ends too,
  which is enough for Stockfish.
- A new Stockfish is a change of `stockfish.json`, which holds the version, the addresses and the checksums.
- On macOS, signing the app signs the engine too ([#6](https://github.com/Shumini/Chesson/issues/6)).
