# Deploying purr on servers

This page is for operators who want to put `purr` on hosts where every binary
is reviewed: production servers, bastions, golden images, login banners. It
covers what the binary does at runtime and how to verify the copy you deploy.

## What the binary does

- **No network access.** `purr` fetches nothing: there is no self-update,
  telemetry, or update check, and the `Public IP` field is unimplemented and
  always empty.
- **Display-server and D-Bus queries, only inside a desktop session.** The
  `WM` field asks the display server which window manager is running,
  depending on `XDG_SESSION_TYPE`. With `wayland` it connects to the
  compositor's socket, asks the kernel for the PID at the other end
  (`SO_PEERCRED`), and reads that process's name from `/proc/<pid>/comm`. It
  sends nothing over the socket and loads no Wayland library. With `x11` it
  runs `xprop` (and `wmctrl` as a fallback) against `$DISPLAY`, which can
  point at a remote X server. Any other value, including `tty` for SSH and console logins,
  skips both. The `Song` field queries the D-Bus session bus. It is off by
  default and connects only when the bus address is a local Unix socket,
  never a `tcp:` or `unixexec:` address. On hosts where every binary is
  reviewed, drop `WM` from a reviewed `--config` to rule these paths out
  entirely.
- **Read-only.** It reads system state and writes nothing but its output to
  stdout. The one exception is `purr generate`, which writes a config file
  when you run it.
- **No privileges needed.** Run it as an unprivileged user. It requires no
  setuid, capabilities, or root.
- **No runtime-loaded libraries.** The Linux binary links only glibc and
  `libgcc_s`, and loads no other shared library itself: no `librpm`, no
  `libsqlite3`, no `libwayland-client`. Every probe reads the kernel and
  files directly or runs one of the commands below. (glibc itself may load
  the host's NSS modules, e.g. for LDAP users, when purr looks up the
  current user's name.)

### What it reads

- Kernel and hardware state under `/proc` and `/sys`, `/etc/os-release`, and
  package databases (dpkg, rpm, pacman, and others) for the `Packages` count.
  On RPM-based systems it reads rpm's SQLite database
  (`/var/lib/rpm/rpmdb.sqlite`) read-only, as Fedora and RHEL 9+ keep it.
  Where there is none (older or other rpm database formats, as on openSUSE),
  or its write-ahead log still holds changes, it runs `rpm -qa` instead.
  `RUST_LOG=purr_lib=debug` logs which of the two it used and why.
- The config file, if one exists, at the path `purr config-path` prints
  (`$XDG_CONFIG_HOME/purr/config.toml` on Linux). Pass `--no-config` to ignore
  it, or `--config <file>` to use a reviewed one.
- Environment variables, mainly `HOME`, `SHELL`, `TERM`, `TERM_PROGRAM`, `VISUAL`,
  `EDITOR`, `LANG`, `LC_ALL`, `XDG_*`, `NO_COLOR`, and `DBUS_SESSION_BUS_ADDRESS`
  (Song only), plus `XDG_SESSION_TYPE`, which selects the WM
  probe's path. On Wayland, `WAYLAND_DISPLAY` and `XDG_RUNTIME_DIR` locate
  the compositor's socket; on X11, `xprop` reads `DISPLAY`.
- An image file, only when you pass `--backend kitty --source <png>`.

### Commands it may run

This section covers Linux, the server platform. The macOS build also runs
`sysctl`, `sw_vers`, `defaults`, `brew`, `port`, `system_profiler`, `vm_stat`,
and `ipconfig` for the same purposes.

Some fields shell out to a program and parse its `--version` or query output.
Each program is resolved through `PATH` and run with fixed arguments; nothing
from config or the environment is passed to a shell. A missing program leaves
the field empty.

| Field | Command | Default preset |
|---|---|---|
| Shell | `<basename of $SHELL> --version` | yes |
| WM | `xprop`, `wmctrl` (only when `XDG_SESSION_TYPE=x11`) | yes |
| DE | `plasmashell`, `gnome-shell`, `xfce4-session`, … `--version` (desktop sessions only) | yes |
| Theme, Icons, WM Theme | `gsettings get …` (only if `gsettings` is installed, and only when `DISPLAY` or `WAYLAND_DISPLAY` is set) | yes |
| Terminal Font, Font | `gsettings get …` (only if `gsettings` is installed) | yes |
| Packages | `rpm -qa` (RPM hosts without a readable `rpmdb.sqlite`), `xbps-query -l`, `apk info` (only when found on `PATH`; Alpine reads its database first) | yes |
| Java, Python, Node, Rust | `java -version`, `python3 --version` (or `python`), `node --version`, `rustc --version` | no (`--all` only) |

On a headless server without a desktop installed, these programs are absent and
their fields stay empty. To pin exactly which fields
are probed, generate a config (`purr generate`), trim its field list, review
it, and pass it with `--config`.

## Getting a verified binary

Use the prebuilt GitHub release archives, which are built by the release
workflow from the tagged commit and the committed `Cargo.lock`:

- `purrfetch-x86_64-unknown-linux-gnu.tar.xz`
- `purrfetch-aarch64-unknown-linux-gnu.tar.xz`

They are built on Ubuntu 22.04 and link against glibc, so the host needs
glibc 2.35 or newer.

Verify an archive before you deploy it:

```bash
tag=v1.2.0   # the release you are deploying
target=x86_64-unknown-linux-gnu
gh release download "$tag" --repo justin13888/purrfetch \
  --pattern "purrfetch-$target.tar.xz" --pattern "purrfetch-$target.tar.xz.sha256"
sha256sum -c "purrfetch-$target.tar.xz.sha256"

# Signed build provenance: proves the archive came from this repository's
# release workflow (releases published after this was introduced).
gh attestation verify "purrfetch-$target.tar.xz" --repo justin13888/purrfetch

tar -xJf "purrfetch-$target.tar.xz"
install -m 0755 "purrfetch-$target/purr" /usr/local/bin/purr
```

The archive also contains the man page (`man/purr.1`) and shell completions.
For configuration management, mirror the archive internally and pin its
SHA-256 rather than fetching `releases/latest` at deploy time.

To build from source instead, use the locked dependency graph:

```bash
cargo install --locked purrfetch
```

## Updates

The project is in maintenance mode: releases are cut for security fixes, and
dependencies are only upgraded to resolve published advisories. See
[`SECURITY.md`](../SECURITY.md) for the policy and how to report a
vulnerability. To upgrade, deploy the new verified archive the same way.
