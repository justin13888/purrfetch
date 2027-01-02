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

### What earns a dependency

Code in the Linux binary, the one deployed on servers, comes from a crate only
if both of these hold:

1. **Need.** An ordinary run uses it.
2. **Replacement risk.** Our own version would be long, subtle, or a parser of
   untrusted input. Under about 60 obvious lines, we write it ourselves.

Three things can still rule a crate out:

- **Unique cost:** the crates, lines, and `unsafe` code only it brings in.
- **Trust:** who maintains it, how widely it is used and reviewed, and its
  advisory history.
- **Exposure:** IPC, subprocesses, and environment handling at run time; proc
  macros and build scripts at build time.

Enable only the features in use. Dev-dependencies may serve as test oracles
for our own code. To list what the Linux binary contains:

```bash
cargo tree --locked -e normal,build --target x86_64-unknown-linux-gnu
```

The macOS and Windows builds do not meet this bar yet: they also use
`libmacchina` and `sysinfo`, and the Windows build uses `crossterm`.

## Release integrity

Release binaries make no network calls. Every release archive ships with a
SHA-256 checksum. Releases after 1.1.0 also carry signed build provenance
(`gh attestation verify`). See
[`docs/server-deployment.md`](docs/server-deployment.md) for verification
steps and a description of what `purr` reads and runs.
