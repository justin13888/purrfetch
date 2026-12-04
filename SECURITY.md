# Security policy

## Supported versions

purrfetch is in maintenance mode. Only the latest release receives fixes.

## Reporting a vulnerability

Report vulnerabilities privately through
[GitHub private vulnerability reporting](https://github.com/justin13888/purrfetch/security/advisories/new),
not in a public issue. Include the affected version, platform, and steps to
reproduce.

## Dependency policy

- Dependencies are upgraded only to resolve a published security advisory,
  using the smallest change that removes it, usually a lockfile-only
  `cargo update -p <crate> --precise <version>`.
- Every pull request and a daily scheduled run check the locked dependency
  graph with [cargo-deny](deny.toml) and the workflows with zizmor. A
  scheduled failure opens a `security` issue for the maintainer.
- Dependabot security updates are enabled. Routine version-update PRs are
  disabled.
- Accepted advisories, for example unmaintained crates with no
  vulnerability, are listed with their reason in [`deny.toml`](deny.toml).

## Release integrity

Release binaries make no network calls. Every release archive ships with a
SHA-256 checksum. Releases after 1.1.0 also carry signed build provenance
(`gh attestation verify`). See
[`docs/server-deployment.md`](docs/server-deployment.md) for verification
steps and a description of what `purr` reads and runs.
