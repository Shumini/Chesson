# ADR 0030: Puzzle packs come from GitHub Releases, with a signed list

Date: 2026-12-25. Status: accepted. Carries out what [ADR 0023](0023-puzzle-packs-and-training.md) left open.

## Context

Puzzle packs are downloaded on first need (FR-DAT-01). They are checked by hash and signature (NFR-SEC-06), a broken
download goes on where it was, and 1 GB of the disk stays free (NFR-SAFE-02). There is no server of our own, and the
app may contact only hosts that its Network page lists (FR-DAT-08).

## Decision

- **The packs are files of one release on GitHub** with the fixed tag `puzzle-packs`. Its address never changes, so the
  app needs no request to find it. GitHub sends the download on to a second host. Both are in `CONTACTS`, the list of
  hosts in `crates/net`, and a redirect to any other host is refused.
- **One signed list, `catalogue.json`,** names the newest version of each pack with its size and SHA-256. The signature
  is Ed25519 over the text of the list, after a fixed prefix that says what the signature is for. The list is a string
  inside the file, so that what was signed is never put into another form before it is checked.
- **The app has the public key. The private one is with the project owner,** and in a GitHub environment that only runs
  on `main` can use. The program that signs refuses a key that doesn't fit the app.
- **`crates/puzzles` (`chesson-puzzles`) has everything that the app does with packs.** The builder uses its format, so
  the two can't differ.
- **`aws-lc-rs` checks signature and hash.** The app has it already for TLS ([ADR 0015](0015-network-client.md)).
- **`fs4` asks how much of the disk is free.** The standard library can't, and our own code would be unsafe calls for
  three systems.
- **`zstd` unpacks**, as in the builder. It is the reference implementation, in C.

## Alternatives

- A signature for each pack: an old pack with a valid signature could then be offered as a new one under another name.
- minisign, as Tauri's updater uses: one more format and library for the same Ed25519 signature.
- Our own server or a CDN: costs and care for a file that changes once a month. The list can point there later.
- `ruzstd`, a decoder in Rust: several times slower, for a file whose hash was checked before.

## Consequences

- Somebody who can write to the repository's releases can delete the packs, or bring back a list from before, but can't
  make the app install anything that wasn't signed. The app never replaces a pack with an older one.
- A new key needs an update of the app. Until then, older versions keep their packs but get no new ones.
- A new format of the packs is a new `format` in the list. Versions of the app that don't know it leave it out.
- New dependencies in the app: `zstd` (BSD-3-Clause), `fs4` (MIT or Apache-2.0).
