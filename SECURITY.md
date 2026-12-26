# Security

Please report vulnerabilities privately, not in a public issue or pull request:
[open a private report](https://github.com/Shumini/Chesson/security/advisories/new), or use the
"Report a vulnerability" button on this repository's Security tab. Only the maintainers can read it.

Include the version or commit, your operating system, the steps to reproduce it and what an attacker could do.
If a game, PGN or engine file triggers it, attach the smallest one that does.

We aim to reply within 7 days, and to ship a fix for a critical vulnerability within 7 days of confirming it.
We tell you when the fix is out and credit you in the advisory unless you ask us not to.

Chesson has no release yet, so only the `main` branch gets fixes.

## Is this download real?

Releases are only on [this repository's page](https://github.com/Shumini/Chesson/releases). GitHub builds them from a
tagged commit, and signs them in steps of their own, after the maintainer approved it. How:
[docs/specs/release-drafts.md](docs/specs/release-drafts.md).

- **Updates** that the app downloads itself are signed. It checks that before it installs one, and deletes what isn't
  ours.
- **macOS** checks the app when it is opened for the first time.
- **Linux:** each release has `SHA256SUMS` and its signature `SHA256SUMS.asc`. After `gpg --import signing-key.asc`:
  `gpg --verify SHA256SUMS.asc SHA256SUMS && sha256sum --check --ignore-missing SHA256SUMS`. The rpm packages are signed
  with the same key.
- **Windows:** the first test versions aren't signed, so Windows warns before it runs them. Compare the checksum:
  `Get-FileHash <file>` in PowerShell, and `SHA256SUMS` of the release.

The first release adds the fingerprint of the key here.
