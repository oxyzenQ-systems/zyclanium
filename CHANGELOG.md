# SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

# changelog

all notable changes to zyclanium are documented here. the format
follows keep-a-changelog (https://keepachangelog.com); the versioning
is owner-owned (no agent bumps versions or tags).

## [Released]

v2.0.0-alpha.1

## [v2.0.0-alpha.1] — the registry rehearsal alpha — 2026-12-26

the first registry landing: the owner published `zyclanium`
2.0.0-alpha.1 to crates.io on 2026-12-26 (the tag `v2.0.0-alpha.1`
exists; its GitHub release page is the owner's pending step, and
`--check-update` has no release record to read until it ships). The
cycle kept no running notes under this heading before the release,
so this ledger does not retro-write them - the record of what
shipped is the tag itself (`git log v2.0.0-alpha.1`).

`v1.0.0` is not released; the owner decides when a stable lands.

## [Unreleased]

### Added

- `--check-update`: the family's release check - the system's
  `curl` fetches the latest release record, an hourly per-user
  cooldown, the Update Check report and a named refusal per failure
  (refuses as root); a `check_update` shape under `--print-json`.
- four commit-time gates in the gate-keepers lane, each proven by
  its own planted `--self-test`: the emoji sweep (the old grep -P
  detector never compiled in the C locale), the language gate
  (non-Latin scripts and Indonesian vocabulary), the tracked-names
  gate (the second wall behind .gitignore) and the CI runtime-cap
  gate (every job capped, no schedule on a test lane).
- the commit trailer gate: a tool vendor's attribution line never
  rides a commit - the commit-msg hook refuses the message, and the
  CI lane scans the push range.
- the netrunner root leg grew two block rows: one dd through the
  block layer must move the stream's block_io line and the status
  certificate's offers counter (first green record: the hosted
  runner's kernel 6.8.0-1077-azure, run 52931334776 on 8a94501).
- `-D warnings` in `.cargo/config.toml`: any Rust build warning fails
  the build, the musl target block included.
- the lifecycle ring reader bounds its frame: a frame shorter than
  the 48-byte TaskEvent is skipped before the copy.
- the theme axes: five frameworks (`oQs`, `spaceship`, `focus`,
  `cyberblade` and the `oQs-cosmic` luxury deck, the default) and
  eight palettes (`oQs` the default) on two independent axes -
  `--theme-framework`, `--theme-colors`, the `f` and `t` keys in
  session; the five paint pairwise-distinct frames and every one of
  them is terminal cells and ANSI only.
- `--precision`: the exact counters on every framework's head, the
  exact rates naming their tick window (pages/3s at a 3 s tick).
- the sort metric: `s` cycles cpu, mem, time and wait on every
  framework - the tree's sibling lists and the table's rows take the
  metric at once.
- the help overlay: `h` opens it, `c` closes it - a presentation-state
  change only (no reattach, no rebuild, the previous viewport back).
- the screen-size floor: under 87x25 cells the notice rides instead
  of a clipped frame (the classic 80x24 terminal rides it).
- the schedstats lane: attach ensures kernel.sched_schedstats=1 (the
  one owner-ordered write; the old value is recorded and detach
  restores it), a failed write says so and attach still succeeds,
  and doctor, status and the footer carry the verdict.
- the ZX11 sizing law: the map estate sizes itself from the host
  (cpus x 64, a halving ladder under the machine's memory budget, the
  hard refusal only when one slot per CPU busts it).
- PUBLICATION_POLICY.md, the estate's boundary paper.

### Changed

- the architecture and its eBPF engine are one name: oQs-ZADC
  (Zenlysium Adaptive Dynamic Curiosity); the CI lanes read
  `oQs Guard`; the maintainer agent reads oQs-BW1 (oxyzenQ-systems
  Bot Work 1).
- the Rust minimum equals the default: 1.101.0 (rust-toolchain.toml,
  the `rust-version` floor, every workflow and manifest row).
- `.gitignore` gained the compiled-objects and AI-assistant-scratch
  classes; `git ls-files -i -c --exclude-standard` prints nothing.
- the docs follow the source: the release lane builds from source
  (only a registry package stages `ebpf-prebuilt/`), the stat-record
  era names 6.16 as the dynamic era's start, the ledger carries the
  CI record (Miri 160 tests, the 52-row witness battery), the hosted
  runner's kernel is printed per run and never promised, and doctor
  says today's probes load without BTF while the support matrix
  still requires it.
- one color pipeline: every color is 24-bit oklab SGR on every
  terminal depth (the retired `--force-color` word is an unknown
  command), and every size is SI (base 1000) - the RSS columns and
  the rates included.
- the dynamic ambient: a value bursting within one tick changes its
  color alone and the palette never moves; the style table registers
  once, so the colors stop blinking.
- the release binary carries no host path (`trim-paths`), and the
  copyright range advances tree-wide to 2025-2027.

### Fixed

- the netrunner canary verdict: a FAIL counted inside a subshell rode
  a green verdict (7 checks) while its row read FAIL - the row is
  counted in the arbitration's own shell now, and the run that
  proved it is on record.
- the weekly dependency lane shipped an `ebpf/` lock bump without
  the prebuilt pin it stales (and died at the commit for want of a
  git identity): the lane now carries the reference's parity rider -
  `refresh-prebuilt.sh --check` (the new read-only verdict), then the
  one writer when the pin lags, `ebpf-prebuilt/` staged with the
  locks - and the lane commit is the bot's own.
- the scroll window rides the body's real viewport (the tail rows
  stay reachable on every head); frame 0 opens on the host's real
  gauges and the first sample dashes the interval gauges out instead
  of printing a fabricated 0; no separator lands without its value.
- the block lane stops lying at four billion: read and write bytes
  ride two 64-bit words.
