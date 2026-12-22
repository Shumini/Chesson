# ADR 0015: One crate for the network

Date: 2026-12-22. Status: accepted.

## Context

Chesson fetches games from Chess.com and Lichess, and later puzzle packs. It may contact only hosts it lists, over
verified TLS (NFR-SEC-02), and nothing at all while the player has it offline (FR-DAT-08). Both sites ask for one
request at a time and for a name of the app in each request (NFR-LEG-05). A request has to stop within two seconds of a
cancel (FR-APP-07).

These rules hold for every request, so they can't be left to each caller.

## Decision

**`crates/net` (`chesson-net`) is the only way out.** Its `Site` enum lists the hosts, and a request names a `Site`
and a path, never an address. The client refuses redirects to another host, plain HTTP, and everything while offline.
Requests to one site wait for each other, whoever makes them. `cargo deny` lets no other crate use the HTTP library.

**`crates/online` (`chesson-online`) knows the two sites:** what to ask for, what was fetched so far, and how long to
wait. It hands the games to `crates/import`. A sync is one blocking function, as an import is (ADR 0014).

**The HTTP library is `ureq` with `rustls`.** The app sends one request at a time per site, so async code would bring
a runtime and gain nothing. Each request runs on a thread of its own, which the caller leaves behind when it is
cancelled.

- Certificates are checked by the operating system, through `rustls-platform-verifier`. So a company's own
  certificates and revoked ones are treated as in the browser. On Android that check needs a Java library in the app,
  so there the list of authorities that Firefox uses decides.
- The cryptography is `aws-lc-rs`, the default of `rustls`. The alternative, `ring`, is deprecated there because it
  has no key exchange that is safe from quantum computers.

**Dates are read with the `time` crate,** which Tauri already brings in.

## Alternatives

- `reqwest`: the most used, but built on an async runtime, with a blocking wrapper.
- Tauri's HTTP plugin: lets the UI send requests, which would put the network next to the page's code.
- The system's own TLS (`native-tls`): three different libraries to test, and OpenSSL on Linux.

## Consequences

- A new host is a new `Site`, visible in a review and on the Network page.
- Tests run against a server on the same machine, which the `testing` feature stands in for a site.
- `aws-lc-rs` compiles C code. That adds about ten seconds to a clean build and needs no extra tool on the systems
  the app is built for.
