# purr

Fast, universal, cross-platform fetching tool written in Rust.

Perfect for sharing your [rice](https://www.reddit.com/r/unixporn/) or showing stats on terminal startup.

<p align="center">
  <a href="https://crates.io/crates/purrfetch"><img src="https://img.shields.io/crates/v/purrfetch.svg" alt="crates.io"></a>
  <a href="https://github.com/justin13888/purrfetch/actions/workflows/ci.yml"><img src="https://github.com/justin13888/purrfetch/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://crates.io/crates/purrfetch"><img src="https://img.shields.io/crates/d/purrfetch.svg" alt="downloads"></a>
  <a href="LICENSE"><img src="https://img.shields.io/crates/l/purrfetch.svg" alt="license"></a>
</p>

> **purr is v1 — stable and actively maintained.** A fast, cross-platform, drop-in
> successor to the archived [neofetch](https://github.com/dylanaraps/neofetch).

<p align="center">
  <img src="assets/purr.svg" alt="purr output on Fedora, themed Catppuccin Macchiato" width="700">
</p>

## Why purr?

[neofetch](https://github.com/dylanaraps/neofetch) is archived and no longer maintained. If its look is part of your terminal-startup ritual — the thing you see every time a shell opens — purr keeps exactly that: the same fields, the same `${c1}`..`${c6}` ASCII, the same vibe. The difference is it starts faster than neofetch on every platform measured, and on Linux it's effectively instant. It's an actively maintained [drop-in successor for Linux, macOS, and Windows](#installation).

- **Fast**: probes run in parallel on native Rust; a typical run finishes in ~2.3 ms on Linux over SSH or a console (about half of fastfetch's ~4.5 ms, ~360× faster than neowofetch) and ~29 ms on macOS (on par with fastfetch's ~30 ms, about 14× faster than neofetch). The macOS run and Linux desktop-session numbers are still provisional ([benchmarks](docs/benchmarks.md))
- **Cross-platform**: Linux, macOS, and Windows
- **neofetch-compatible**: matches neofetch's commonly-used info fields, styling, configuration, and `${c1}`..`${c6}` ASCII format. The [parity matrix](docs/neofetch-parity.md) records exactly what's covered and what's intentionally deferred
- **Highly customizable**: TOML config plus CLI flags for separators, colours, per-field options, color blocks, ASCII overrides, JSON output, and a Kitty image backend
- **Modern neofetch replacement**: memory-safe, maintained, and shipped through release-tested channels for Windows, macOS, and Linux

## Gallery

Every render below is a real `purr` run against a curated example preset. The
presets are compiled only when the default-off `example` Cargo feature is
enabled, so you can try them on any machine with:

```bash
cargo run --features example -- --example <preset>
```

The hero image above uses the `fedora-desktop` preset.

| | |
|---|---|
| <img src="assets/examples/arch.svg" alt="purr --example arch"> `purr --example arch` | <img src="assets/examples/nixos.svg" alt="purr --example nixos"> `purr --example nixos` |
| <img src="assets/examples/gentoo.svg" alt="purr --example gentoo"> `purr --example gentoo` | <img src="assets/examples/debian-server.svg" alt="purr --example debian-server"> `purr --example debian-server` |
| <img src="assets/examples/ubuntu.svg" alt="purr --example ubuntu"> `purr --example ubuntu` | <img src="assets/examples/macos.svg" alt="purr --example macos"> `purr --example macos` |
| <img src="assets/examples/windows.svg" alt="purr --example windows"> `purr --example windows` | <img src="assets/examples/void.svg" alt="purr --example void"> `purr --example void` |

## How purr compares

purr's goal is narrow on purpose: **be the neofetch you already know, without
the wait or the abandonware.** If you're choosing a fetch tool:

- **[neofetch](https://github.com/dylanaraps/neofetch)** — the original, archived
  since 2024. purr replicates its default look, fields, flags, and `${c1}`..`${c6}`
  ASCII format (the [parity matrix](docs/neofetch-parity.md) tracks every field),
  while starting faster on both platforms measured: ~2.3 ms against neowofetch's
  ~0.8 s on Linux, and ~29 ms against neofetch 7.1.0's ~0.4 s on macOS
  ([benchmarks](docs/benchmarks.md)). If you want neofetch, maintained, that's
  purr.
- **[fastfetch](https://github.com/fastfetch-cli/fastfetch)** — an excellent,
  very featureful neofetch successor in C with its own JSONC configuration and a
  broader module set. purr trades that breadth for neofetch-style TOML/flag
  compatibility, a smaller single binary, and memory safety (Rust).
- **[macchina](https://github.com/Macchina-CLI/macchina)** — a minimal,
  aesthetics-focused fetch tool in Rust with its own distinct look. purr uses
  its probe engine ([libmacchina](https://github.com/Macchina-CLI/libmacchina))
  on macOS and Windows but targets neofetch's look and configuration surface
  instead.

What purr deliberately does **not** do: neofetch's arbitrary-bash `print_info`
scripting, its 60+ package-manager matrix, or the w3m-era image backends
(kitty is supported; the rest are [intentionally deferred](docs/neofetch-parity.md)).
Portable end-to-end benchmarks against these tools and other maintained fetch
utilities are reproducible via `mise run bench-compare`.

## Installation

Official installation support is intentionally limited to channels exercised
end to end before every release:

| OS | Recommended path | Supported GitHub builds |
|---|---|---|
| Linux | Shell installer; Homebrew is an alternative | x86_64 and aarch64 `.tar.xz` archives |
| macOS | Homebrew | Intel and Apple Silicon `.tar.xz` archives; shell installer |
| Windows | PowerShell installer or MSI | x86_64 `.zip` and `.msi` |

All files are available on the
[latest GitHub release](https://github.com/justin13888/purrfetch/releases/latest).

Deploying to servers? The release binaries make no network calls. See
[`docs/server-deployment.md`](docs/server-deployment.md) for how to verify an
archive and exactly what `purr` reads and runs.

### Linux

Use the shell installer:

```bash
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/justin13888/purrfetch/releases/latest/download/purrfetch-installer.sh | sh
```

For a manual installation, download
`purrfetch-x86_64-unknown-linux-gnu.tar.xz` or
`purrfetch-aarch64-unknown-linux-gnu.tar.xz` from the latest release.
Homebrew is also supported:

```bash
brew install justin13888/tap/purr
```

### macOS

Homebrew is recommended on both Intel and Apple Silicon:

```bash
brew install justin13888/tap/purr
```

The shell installer is also supported:

```bash
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/justin13888/purrfetch/releases/latest/download/purrfetch-installer.sh | sh
```

For a manual installation, download `purrfetch-x86_64-apple-darwin.tar.xz`
for Intel or `purrfetch-aarch64-apple-darwin.tar.xz` for Apple Silicon.

### Windows

Use the PowerShell installer:

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://github.com/justin13888/purrfetch/releases/latest/download/purrfetch-installer.ps1 | iex"
```

The latest release also provides
`purrfetch-x86_64-pc-windows-msvc.msi` and a portable
`purrfetch-x86_64-pc-windows-msvc.zip`.

### Cargo

[Install Rust](https://www.rust-lang.org/tools/install), then choose the stable
crates.io release or the current Git branch:

```bash
# Stable release from crates.io
cargo install --locked purrfetch

# Current master from Git
cargo install --locked --git https://github.com/justin13888/purrfetch.git purrfetch
```

### Mise

[Mise](https://mise.jdx.dev/) installs purr through its Cargo backend, so Rust
must already be installed:

```bash
# Stable release from crates.io
mise use -g cargo:purrfetch@latest

# Current master from Git
mise use -g cargo:https://github.com/justin13888/purrfetch@branch:master
```

Homebrew installs `man purr` and bash, zsh, and fish completions. GitHub
archives bundle the same files for manual installation. On Windows,
`purr.ps1` ships in the ZIP and MSI; dot-source it from your PowerShell
`$PROFILE` to enable completion.

### Upgrading

Upgrade through the channel you installed with: re-run the shell or PowerShell
installer one-liner, `brew upgrade purr`, `cargo install --locked purrfetch`,
or the newer MSI. `purr` itself never downloads or installs anything.

### Deferred distribution channels

`.deb`, `.rpm`, Nix, winget, Scoop, Alpine, AUR/Arch, and Fedora COPR are
deferred pending demonstrated demand and repeatable end-to-end validation.
Dormant prototype recipes remain in the repository, but may be stale and are
not official installation channels. See the
[packaging support matrix](packaging/README.md) for the maintainer policy.

## Usage

Run `purr` with no arguments for the neofetch-style output. Useful flags:

| flag | effect |
|---|---|
| `--all` | show every probe |
| `--json` | structured JSON output |
| `-L`/`--logo`, `--off` | logo only · no logo |
| `--ascii_distro <name>` | force a distro logo |
| `--ascii_colors "4 6 1"` | recolour the logo |
| `--separator <s>`, `--no_bold`, `--colors "..."` | text styling |
| `--memory_unit gib`, `--uptime_shorthand tiny`, `--cpu_cores physical` | per-field options |
| `--backend kitty --source <img.png>` | Kitty image backend |
| `--stdout` | plain output (honours `NO_COLOR`) |

The optional `--example [preset]` flag renders curated data instead of live
system information. Install a feature-enabled binary or run it directly:

```bash
cargo install --locked --features example purrfetch
cargo run --features example -- --example <preset>
```

See the [Gallery](#gallery) for available presets.

Run `purr --help` for the full list, or `man purr` for the manual page (also
checked in at [`man/purr.1`](man/purr.1) and bundled in release archives).

### Configuration

purr reads a TOML config (`purr config-path` prints its location; `purr generate`
writes a starter file). Precedence is **defaults < config file < CLI flags**.
Each probe is a labelled entry — either a terse string or a table of options:

```toml
[Neofetch]
title = true
separator = ":"
bold = true

[[Neofetch.probes]]
OS = "OS"                      # terse form

[[Neofetch.probes]]
[Neofetch.probes.CPU]          # rich form
label = "CPU"
cores = "physical"
```

Use a `[Json]` table (or `--json`) for JSON output.

### Parity & supported systems

purr targets neofetch [`ccd5d9f`](https://github.com/dylanaraps/neofetch/blob/ccd5d9f52609bbdcd5d8fa78c4fdb0f12954125f/neofetch):

- [`docs/neofetch-parity.md`](docs/neofetch-parity.md) — dated, field-by-field parity with deferred features
- [`docs/server-deployment.md`](docs/server-deployment.md) — runtime behaviour (no network, files read, commands run) and verifying release archives
- [`docs/os-support.md`](docs/os-support.md) — runtime OS detection, the 50 shipped logos, and the pruned distro list (not installation-channel support)

## Development

- Clone this repository
- Run `mise install` to provision the dev tools and git hooks (see [Tooling](#tooling))
- Run `cargo build` to build the project
- Use `mise run start` (or `cargo run`) to run the project

### Tooling

Dev tools (`hk`, `convco`) and task running are managed with [mise](https://mise.jdx.dev/). Install mise, then provision everything and install the git hooks in one step:

```bash
mise install
```

This installs the tools and, via a `postinstall` hook, runs `hk install --mise` to set up the git hooks. Ensure mise is [activated](https://mise.jdx.dev/getting-started.html) in your shell (or use its shims) so the tools and tasks are on your `PATH`.

Common tasks (run `mise tasks` to list them all):

```bash
mise run start        # build and run purr (forward args: mise run start -- <args>)
mise run test         # test both default and example-feature builds
mise run fmt          # format code in place
mise run lint         # lint both default and example-feature builds
mise run fmt-check    # verify formatting without modifying files
mise run lint-check   # verify clippy lints without modifying files
mise run man          # regenerate man/purr.1 from the CLI definition
mise run completions  # regenerate shell completions in completions/
mise run svg          # regenerate assets/purr.svg + the assets/examples/ gallery (requires freeze)
```

The man page (`man/purr.1`) and the shell completions (`completions/`) are
generated from the `clap` CLI by `examples/gen-man.rs` and
`examples/gen-completions.rs`, so they never drift from `purr --help`. Run
`mise run man` and `mise run completions` after changing any flags
(`mise run man-check` / `mise run completions-check` verify they are in sync).

### Git Hooks

This project uses [hk](https://hk.jdx.dev/) (configured in `hk.pkl`) to manage git hooks, which run through mise:

- **pre-commit** — format and clippy-fix staged Rust files, re-staging the results
- **pre-push** — formatting, lint, and test checks, plus a Conventional Commits check
- **commit-msg** — Conventional Commits linting via `convco`

`mise install` installs these automatically. To (re)install them manually, run `hk install --mise`.

### Commit messages

Commits must follow [Conventional Commits](https://www.conventionalcommits.org/) — enforced by `convco` (commit-msg hook, pre-push, and CI). Version bumps and the `CHANGELOG.md` are derived from these messages by [release-plz](https://release-plz.dev/).

### Releasing

Releasing is two steps: release-plz opens a version-bump PR automatically, then a maintainer manually dispatches the promotion run that tags and publishes. Merging the release PR alone publishes nothing.

- [`docs/releasing.md`](docs/releasing.md) — the dispatch step, the gates promotion enforces, and how to retry a failed release

### Benchmarking

#### End-to-end comparison (hyperfine)

`mise run bench-compare` provisions pinned
[hyperfine](https://github.com/sharkdp/hyperfine), fastfetch, and hyfetch (for
`neowofetch`) for the task; the plain `cargo run` form needs hyperfine on
`PATH`. The portable runner builds purr in release mode and compares it with
every available supported competitor: fastfetch, macchina, neofetch, neowofetch,
screenFetch, and NerdFetch. Missing or unusable tools produce a coloured warning and are skipped.

The primary performance contract with
[fastfetch](https://github.com/fastfetch-cli/fastfetch) compares clean, non-TTY
runs with user configuration disabled and a matched default module set. This
avoids treating purr's `--all` probes as equivalent to another tool's defaults.

```bash
mise run bench-compare
# or: cargo run --release --example bench-compare
```

The benchmark disables user configuration where each tool supports it, drains
the complete rendered output through a pipe, warms each command five times, and
records at least 20 measured runs. This is process-completion latency, not
time-to-first-paint. The runner then builds purr with `--features profile` into
`target/bench-profile` and aggregates cold per-span timings (median/p95 of each
probe, readout init, and subprocess) over 20 runs, and prints a report-only
budget verdict: purr's median must beat fastfetch's (hard) and stay ≤ 25 ms
(soft).

Results are written to the ignored `bench-results.json` and
`bench-results.md` files. Both include the host and tool versions, exact
commands, sampling policy, skipped-tool reasons, hyperfine measurements, peak
RSS (hyperfine 2+), purr's binary size, span timings, and the verdict so results
from different operating systems and machines can be interpreted in context.
Reference results per OS, budgets, and method are recorded in
[`docs/benchmarks.md`](docs/benchmarks.md); the `Benchmark` workflow re-runs the
comparison weekly on Linux and macOS runners as an indicative, non-blocking report.

#### Probe microbenchmarks (criterion)

Benchmarks each probe individually, grouped by expected cost (fast, I/O-heavy, subprocess). Also measures the cold construction cost of each system readout (native on Linux, `libmacchina` elsewhere).

```bash
cargo bench
```

HTML reports are written to `target/criterion/`.

#### Runtime profiling

**Tracing spans** — prints per-probe and per-subprocess timing at `debug` level:

```bash
RUST_LOG=debug cargo run --release -- --all
```

**Chrome trace** — produces `purr-trace.json` viewable in [Perfetto](https://ui.perfetto.dev):

```bash
cargo run --release --features profile -- --all
```

**Flamegraph** — requires `cargo install flamegraph` and `perf` (Linux):

```bash
cargo flamegraph --profile profiling -- --all
```

## Community packaging

Repology tracks packages maintained outside purr's official release process.
A listing there does not make a channel part of the
[supported installation matrix](#installation).

Package version across repositories:

[![Packaging status](https://repology.org/badge/vertical-allrepos/purrfetch.svg)](https://repology.org/project/purrfetch/versions)

<!-- Repology may file these packages under `purr` once they propagate; if the
badge shows "no data", switch the project name in the two URLs above to `purr`. -->

## FAQ

Q: Why did you write another fetch tool?
A: It's feature-rich, fast, and written in a memory-safe language (Rust). The goal is to make it a modern, well-maintained replacement for neofetch and more.

Q: Why not contribute to an existing fetch tool?
A: I want to start from a clean state, including the features the community wants, and make it run well across the supported Linux, macOS, and Windows targets.

Q: What does purr use to fetch metrics under the hood?
A: On Linux, purr reads the system itself (`/proc`, `/sys`, and package databases). On macOS and Windows it uses the `libmacchina` crate for most system-related info. Native probes (GPU driver, GTK font, MPRIS now-playing, …) and a neofetch-compatible renderer sit on top.

Q: Why does purr implement some probes itself instead of using an existing library?
A: purr is MIT-licensed and ships as one self-contained binary, so every library it links becomes part of what you run and redistribute. Where a library would add code under a license that doesn't fit MIT, or load system libraries at runtime, purr implements the probe itself. For example, purr counts RPM packages by reading rpm's SQLite database directly, because the library it used before linked GPL-3.0 code into Linux builds.

Q: Why threads instead of an async runtime?
A: Each probe runs on its own scoped OS thread and streams its result to the renderer as it completes. Probes are dominated by blocking syscalls and subprocesses, so an async runtime (tokio, smol, …) would add binary size and complexity without improving wall-clock time — the slowest probe bounds the run either way.

## Issues

If you encounter any issues, please open an issue on the GitHub repository.

## Contributing

Feel free to submit an issue or PR on GitHub.

> Notice: Looking for submissions/suggestions of new ASCII arts: <https://github.com/justin13888/purrfetch/issues/1>

## Credits

purr stands on two projects in particular:

- **[neofetch](https://github.com/dylanaraps/neofetch)** — the ASCII distro logos
  (`${c1}`..`${c6}` markers included) and the layout purr replicates are ported
  from neofetch, along with its field-formatting behavior. Thank you, Dylan
  Araps and the neofetch contributors.
- **[macchina](https://github.com/Macchina-CLI/macchina) / [libmacchina](https://github.com/Macchina-CLI/libmacchina)** —
  libmacchina powers most of purr's probes on macOS and Windows, and purr's
  native Linux readouts follow its behavior. Instead of forking, purr pushes
  probe performance tweaks upstream to libmacchina directly, so improvements
  land in both projects.

See [NOTICE.md](NOTICE.md) for full third-party attributions.

## License

This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details.

purr ports ASCII logos and parity logic from [neofetch](https://github.com/dylanaraps/neofetch) (also MIT). See [NOTICE.md](NOTICE.md) for third-party attributions.
