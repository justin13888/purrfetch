# Benchmarks

This page records purr's reference performance numbers on each supported desktop platform. The
README's headline numbers come from here. Tracking issue:
[#39](https://github.com/justin13888/purrfetch/issues/39).

## Budgets

Each OS is judged on its own reference machine:

| Budget | Rule | On a miss |
|---|---|---|
| HARD | purr's median wall time is below fastfetch's median on the same machine | file a perf issue and link it from #39 |
| SOFT | purr's median wall time is ≤ 25 ms | warning only |

The neofetch speedup is reported for information. The README states a single "N× faster" figure
only if it holds on every platform; otherwise it states the figure per OS.

## Method

Run everything with one command:

```bash
mise run bench-compare
```

mise installs the pinned hyperfine, fastfetch, and hyfetch (which provides `neowofetch`, the
maintained neofetch fork) for this task only. Tools that are missing or fail are skipped with a
warning. The run writes `bench-results.json` and `bench-results.md` at the repository root; both
are git-ignored. It measures three things:

1. **End-to-end wall time and peak RSS.** hyperfine runs each tool with 5 warmups and at least 20
   measured runs. User configuration is disabled, and stdout is drained through a pipe. hyperfine 2
   records the median, mean ± σ, min, and max wall time, plus each run's peak resident set size.
   Peak RSS is per process: for script-based tools such as neowofetch it is the largest process
   observed, not the sum of the process tree.
2. **Cold span timings.** purr is built a second time with `--features profile`, into
   `target/bench-profile` so it never replaces the binary hyperfine timed. This build runs 20 times,
   one process per run, and the median and p95 of every tracing span are aggregated: `probe: <field>`,
   `init_readout: <kind>`, `subprocess: <cmd>`, and the top-level `render`. Probes run in parallel,
   so spans overlap and do not sum to the wall time. These runs are not warmed up, so they read
   slower than the hyperfine median. Use them to attribute cost between probes, not as the headline
   number. The Shell probe versions purr's parent process, which here is hyperfine or bench-compare
   rather than your shell.
3. **Binary size** of the stripped release binary (`target/release/purr`).

The verdict is printed at the end of the run and also appears in both result files. It never
changes the exit code.

The `Benchmark` workflow (`.github/workflows/bench.yml`) runs the same command on `ubuntu-latest`
and `macos-15` every week and on manual dispatch, and uploads the result files as artifacts. Shared
runners are noisy, so those numbers are only indicative; the reference numbers below come from
dedicated machines.

For a reference run: plug the machine into power, close heavy applications, check that the load
average is near zero, and run the command twice, keeping the second run.

## Linux

Measured on 2026-12-05 at commit `49b7d2b` (master `977dd4a`, the native Linux readouts, plus the
two fixes below).

**Machine:** AMD Ryzen 7 7800X3D (16 threads), 92 GiB RAM, MSI MEG X870E GODLIKE (MS-7E48), Fedora
Linux 45 (Silverblue 45.20261119.1), kernel 7.3.4-300.fc45.x86_64, `amd-pstate-epp` with the
`performance` energy preference.

**Conditions:** an SSH login on a shared host (`XDG_SESSION_TYPE=tty`, no `DISPLAY` or
`WAYLAND_DISPLAY`). Load average 3.2–4.8 on 16 threads from other users' desktop applications. That
is not near zero, but it is a tenth of the provisional run's load and steady across both runs of the
pair. Without a display, neither purr nor fastfetch reports DE, WM, WM Theme, Theme, or Icons, so
this run measures the headless and terminal-only path. See [Desktop sessions](#desktop-sessions)
for the cost of those fields.

**Tools:** purr 1.1.0, fastfetch 2.69.0, neowofetch (Neofetch 8.1.0, from hyfetch 2.1.0), hyperfine
2.0.0. neofetch itself was not installed.

| Tool | Median (ms) | Mean ± σ (ms) | Min (ms) | Max (ms) | Median peak RSS (MiB) |
|---|---:|---:|---:|---:|---:|
| purr | 2.3 | 2.3 ± 0.2 | 1.9 | 5.1 | 5.1 |
| fastfetch | 4.5 | 4.5 ± 0.3 | 3.9 | 5.3 | 7.5 |
| neowofetch | 832.4 | 839.2 ± 32.9 | 815.7 | 973.3 | 37.9 |

**Binary size:** purr release binary is 4,092,632 bytes (3.90 MiB), down from 6.45 MiB because the
Linux build no longer links libmacchina.

**Verdict:**

- HARD: **PASS**. purr median 2.3 ms vs fastfetch median 4.5 ms. Both runs of the pair agreed.
- SOFT: **PASS**. 2.3 ms ≤ 25 ms.
- neowofetch: purr is about 360× faster (median 832.4 ms).

**Slowest cold spans** (20 runs, traced build, same conditions):

| Span | Median (ms) | p95 (ms) |
|---|---:|---:|
| render (whole probe phase) | 1.69 | 1.87 |
| probe: Packages | 1.41 | 1.58 |
| pkg_manager: flatpak | 0.95 | 1.01 |
| probe: GPU (`gpu_udev`) | 0.72 | 0.81 |
| probe: CPU | 0.28 | 0.32 |
| probe: Shell | 0.26 | 0.33 |
| probe: Resolution | 0.16 | 0.21 |
| pkg_manager: rpm (`rpmdb.sqlite`) | 0.14 | 0.19 |

Package counting bounds the run, mostly the flatpak directory walk (68 refs). rpm packages are
read from `rpmdb.sqlite` without running `rpm`. Every other probe finishes in well under 0.5 ms.

**Fixed before this run.** The first pair on master `977dd4a` failed HARD: purr median 5.1 ms vs
fastfetch 4.5 ms. Two causes were fixed on the same branch:

- Theme, Icons, and WM Theme ran three `gsettings` subprocesses (about 3.5 ms, bounding the run)
  even without a display. neofetch skips these fields without `$DISPLAY`, so purr now skips them
  unless `DISPLAY` or `WAYLAND_DISPLAY` is set.
- The native package readout spawned `xbps-query` and `apk` on every host and let the spawn fail.
  It now looks them up on `PATH` first, as libmacchina did.

**Changes from the provisional run (Fedora 44, purr before the native readouts):** purr went from
4.0 to 2.3 ms and fastfetch stayed at 4.5–4.6 ms. neowofetch dropped from 1749 to 832 ms, mostly
because the provisional run was under a load of about 30 and in a desktop session. fastfetch counts
one fewer rpm package than `rpm -qa` on this host (2013 vs 2014); purr agrees with `rpm -qa`.

### Desktop sessions

Inside a desktop session, Theme, Icons, and WM Theme each run `gsettings`. On the same machine,
setting only `DISPLAY` raises purr from 2.8 to 5.4 ms (both measured through `env`, 600+ runs). That
would put a GNOME session at or above fastfetch's headless 4.5 ms. fastfetch's own desktop cost
was not measured here because the host's desktop session belongs to another account. Re-run
`mise run bench-compare` from a terminal inside the desktop session to settle the desktop HARD
budget.

## macOS

> **Provisional.** This run was measured plugged in, but not on an idle system (load average about
> 3.5–4.9 on 12 cores, chat and terminal applications running). HARD passed in both runs of the
> pair, but purr's margin over fastfetch (1.5 ms) is within one standard deviation of either tool.
> An earlier pair under a load spike to about 14 passed once and failed once (purr 53.1 ms vs
> fastfetch 39.2 ms). It needs a re-run on an idle system before the macOS item in #39 can be
> ticked.

**Machine:** Apple M3 Pro (12 cores), 36 GiB RAM, MacBook Pro (Mac15,7), macOS 26.6.1 (25G76).

**Tools:** purr 1.1.0 (with the IOKit GPU probe from #43), fastfetch 2.69.0, neofetch 7.1.0
(Homebrew), neowofetch (Neofetch 8.1.0), hyperfine 2.0.0.

| Tool | Median (ms) | Mean ± σ (ms) | Min (ms) | Max (ms) | Median peak RSS (MiB) |
|---|---:|---:|---:|---:|---:|
| purr | 28.9 | 29.5 ± 4.0 | 25.9 | 64.6 | 11.9 |
| fastfetch | 30.4 | 31.5 ± 3.2 | 27.9 | 44.8 | 16.9 |
| neofetch | 408.1 | 429.4 ± 37.2 | 399.1 | 500.8 | 21.7 |
| neowofetch | 11796.3 | 11799.0 ± 457.5 | 10708.1 | 12554.7 | 39.1 |

**Binary size:** purr release binary is 2,016,160 bytes (1.92 MiB).

**Verdict:**

- HARD: **PASS**. purr median 28.9 ms vs fastfetch median 30.4 ms (the first run of the pair:
  26.7 ms vs 30.6 ms).
- SOFT: **WARN**. 28.9 ms > 25 ms.
- neofetch: purr is about 14× faster than neofetch 7.1.0 (median 408.1 ms) and about 400× faster
  than neowofetch (median 11796.3 ms). bench-compare prefers `neofetch` when it is installed, so the
  printed verdict uses neofetch here; the Linux host had only neowofetch.

**Slowest cold spans** (20 runs, traced build, same load):

| Span | Median (ms) | p95 (ms) |
|---|---:|---:|
| render (whole probe phase) | 22.78 | 26.83 |
| probe: Packages | 21.61 | 25.49 |
| subprocess: brew | 18.46 | 21.26 |
| probe: Resolution | 17.06 | 21.99 |
| probe: OS | 15.52 | 19.18 |
| probe: WM Theme | 14.14 | 17.27 |
| probe: Icons | 9.49 | 10.25 |
| subprocess: gsettings (2 per run) | 9.41 | 10.24 |
| probe: Theme | 9.26 | 9.98 |
| subprocess: sw_vers (2 per run) | 7.91 | 9.38 |
| subprocess: defaults (2 per run) | 6.95 | 9.00 |
| probe: Memory | 6.07 | 8.64 |
| probe: GPU (`gpu_iokit`) | 0.17 | 0.29 |

The GPU probe now reads the IORegistry in process and takes about 0.2 ms, down from about 165 ms
for the `system_profiler` subprocess it replaced (#43). Homebrew package counting (`brew`) now
bounds the run, followed by the `sw_vers`, `defaults`, and `gsettings` subprocesses behind OS,
Resolution, and the theme probes. Under heavy load these subprocesses slow purr down more than
fastfetch, which starts none.
