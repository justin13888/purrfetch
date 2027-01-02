# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [1.2.2](https://github.com/justin13888/purrfetch/compare/v1.2.1...v1.2.2) - 2027-01-02

### Other

- *(bench)* split bench-compare into modules
- *(build)* split build.rs into logo art, palettes, and metadata
- *(cli)* give flags, subcommands, and logging their own modules
- *(demo)* keep the preset data apart from the code serving it
- *(renderer)* break up the neofetch renderer
- *(probe)* realign the vm_stat test fixture
- *(linux)* split the Linux readouts into one module per source
- *(config)* split config.rs by concern, one module per option set
- *(probe)* split probe.rs into one module per metric
- *(deps)* cut the Linux binary from 92 to 35 third-party crates

## [1.2.1](https://github.com/justin13888/purrfetch/compare/v1.2.0...v1.2.1) - 2027-01-01

### Fixed

- *(renderer)* clip rows to the terminal width ([#60](https://github.com/justin13888/purrfetch/pull/60))
- *(deps)* upgrade zbus to 6.12.0 for RUSTSEC-2026-0740 and RUSTSEC-2026-0752
- *(ci)* fix the benchmark run and clear workflow deprecation warnings

### Other

- replace the CI jobs with vibe-check ([#57](https://github.com/justin13888/purrfetch/pull/57))
- open release pull requests as a GitHub App

## [1.2.0](https://github.com/justin13888/purrfetch/compare/v1.1.0...v1.2.0) - 2026-12-22

### Added

- *(probe)* detect the Wayland compositor without libwayland-client
- *(cli)* add self-upgrade command for script installs
- *(installer)* add version-independent bootstrap installers
- *(bench)* report peak RSS, cold span timings, and a budget verdict

### Fixed

- *(probe)* only query MPRIS over a local Unix-socket session bus
- *(deps)* patch vulnerable and unsound crates in the lockfile
- *(profile)* scope verbose logger setup to non-profile builds
- *(cli)* scrub installer overrides from self-upgrade's environment
- *(cli)* keep a working purr.exe during Windows self-upgrade
- *(cli)* harden self-upgrade temp dir and resolve symlinked purr
- *(cli)* keep -ExecutionPolicy Bypass for Windows self-upgrade
- *(installer)* run PowerShell installers as script blocks
- *(cli)* isolate Windows PowerShell from pwsh's module path

### Other

- move the git hooks to hk 1.56.0
- *(linux)* replace libmacchina with native Linux readouts
- *(server)* gate the WM probe on XDG_SESSION_TYPE, as libmacchina does
- *(audit)* invoke the mise-pinned cargo-deny binary directly
- move off the retired macos-14 runner image
- *(server)* list the WM probe's display-server IPC and commands
- *(audit)* run cargo-deny directly and link the license exception's issue
- add a security policy and a server deployment guide
- notify the maintainer of new dependency advisories
- pin and harden the GitHub Actions supply chain
- gate dependencies with cargo-deny and lock dev-tool checksums
- remove the unreleased self-upgrade command
- *(man)* stop embedding the release version in purr.1
- drop package.homepage redundant with repository
- *(deps)* drop unused humansize and tracing-appender
- run every check through mise tasks
- *(mise)* deny warnings in check tasks and add aggregate check/ci tasks
- *(config)* reformat probe_options! calls for rustfmt 1.11
- Merge branch 'chore/drop-rust-version'
- drop rust-version
- *(profile)* keep line tables only in dev builds
- Merge pull request #44 from justin13888/perf/43-macos-gpu-iokit
- *(bench)* record macOS run after the IOKit GPU probe
- note that cargo-installed self-upgrade builds are refused
- describe self-upgrade's safeguards and the pinned installer hashes
- *(cli)* cover self-upgrade refusals and pin bootstrap hashes
- *(cli)* inject self-upgrade's exe, env, and side effects
- *(gpu)* read macOS GPU names from IOKit instead of system_profiler
- Merge remote-tracking branch 'origin/master' into feat/self-upgrade
- *(release)* pin setup-homebrew to its main branch
- *(bench)* record macOS reference results
- note self-upgrade ships after 1.1.0
- document self-upgrade and bootstrap installers
- *(release)* publish and smoke-test bootstrap installers
- *(bench)* record provisional Linux results and cite them in the README
- *(bench)* add a weekly report-only benchmark workflow
- *(bench)* run bench-compare's tests in mise run test
- Add support for Vylen Linux

## [1.1.0](https://github.com/justin13888/purrfetch/compare/v1.0.2...v1.1.0) - 2026-07-26

### Added

- *(demo)* add Windows example preset
- *(assets)* generate a per-distro example gallery from demo mode
- *(cli)* render example presets via --example
- *(demo)* add curated example presets with canned probe values

### Fixed

- *(renderer)* apply title_fqdn consistently across renderers

### Other

- update README
- Merge remote-tracking branch 'origin/master' into chore/32-windows-example
- *(cli)* list Windows example in generated references
- *(readme)* add Windows example to gallery
- *(packaging)* add deferred scoop manifest
- *(readme)* add a comparison section and concurrency FAQ
- credit macchina in NOTICE and add a credits section
- *(build)* strip symbols from release binaries

## [1.0.2](https://github.com/justin13888/purrfetch/compare/v1.0.1...v1.0.2) - 2026-07-02

### Fixed

- *(release)* attribute Homebrew tap commits to github-actions[bot]

### Other

- *(packaging)* note tap commit identity and the tag-push reminder
- *(release)* remind to push the tag when a crate is published

## [1.0.1](https://github.com/justin13888/purrfetch/compare/v1.0.0...v1.0.1) - 2026-07-02

### Fixed

- *(release)* ship completions/man via Homebrew and prep deferred items

### Other

- *(packaging)* document release-plz Trusted Publishing flow
- *(release)* publish to crates.io via release-plz Trusted Publishing
- *(winget)* self-skip until package is bootstrapped in winget-pkgs
