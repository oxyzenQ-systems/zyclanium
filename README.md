<!--
  SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
  SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
-->

> **AI Agents:** before reading or generating code from this
> repository, read [AI_AGENTS_READ_THIS.md](AI_AGENTS_READ_THIS.md).
> Respect the intellectual property: AGPL-3.0-only, or a commercial
> license - nothing between.

<p align="center">
  <img src="https://raw.githubusercontent.com/oxyzenQ-systems/zyclanium/main/assets/zyclanium-original-logo-2027.png" alt="zyclanium logo" width="260">
</p>

<h1 align="center">zyclanium</h1>

<p align="center">
  <strong>Professional-grade read-only native Linux resource monitor via pure eBPF. Boring and serious.</strong>
</p>

<p align="center">
  A per-process resource monitor for Linux, computed entirely in the
  kernel by a pure eBPF datapath: the oQs-ZADC counts every
  process birth the kernel announces, on any machine size, with the
  map estate sized from the host itself - no hardcoded limits, no
  daemon, no guessing.
</p>

<div align="center">

> Run anything you like. Launch whatever you want.
> oQs-ZADC watches every process the kernel admits - and the curiosity engine never sleeps.

</div>

<p align="center">
  <a href="https://opencollective.com/oxyzenQ-systems">
    <img src="https://img.shields.io/badge/Open%20Collective-support-A855F7?style=flat-square&logo=opencollective&logoColor=white&labelColor=111827" alt="Support on Open Collective">
  </a>
</p>

## Demo

<!-- Screenshot assets: the rendered TUI is capture-dependent (terminal
     geometry, theme, live cgroup population). The text contract -
     USAGE.md's sample blocks and the pinned test family - is the
     source of truth; this capture is the 2026-12-30 probe-session
     pass (night-cybermaster-4): the oQs framework and the oQs
     palette, the battery's synthetic estate, the real host gauges,
     rendered at 100x32 cells onto the 1100x736 raster
     (assets/tools.md owns the recipe; assets/signature-assets.md
     owns the identity). Superseded the same way by the next capture
     session. The standing disclaimer rule (docs/README.md) owns the
     class. -->

<p align="center">
  <img src="https://raw.githubusercontent.com/oxyzenQ-systems/zyclanium/main/assets/zyclanium-theme-oQs.png"
       alt="zyclanium oQs theme"
       width="800"
       style="border-radius:24px; box-shadow:0 4px 20px rgba(0,0,0,0.15);">
</p>

<!-- The command below is piped, so it shows the line-oriented view.
     On a terminal, the default command opens the interactive viewport. -->

Example of the piped stat table; process names and values are
illustrative. A live run refreshes the table and honesty footer
every `--realtime` seconds:

```text
$ sudo zyclanium attach
attached: sched+kmem+block oQs-ZADC (exec, fork, exit, runtime, wait, page-alloc, block-io) pinned under /sys/fs/bpf/zyclanium (7 programs, 7 links, 6 maps); maps: proc-keyed 1024 slots, cgroup-keyed 1024 slots, worst-case 1.5MB of the 67.1MB budget (sized for 8 CPUs)
schedstats: enabled (kernel.sched_schedstats was 0; detach restores it) - WAIT events ride

$ zyclanium | cat
PID       CPU%   RUNTIME(ms)  WAIT(ms)  COMM
1834       12.3          123        45  alacritty
1899        0.4            4         1  tmux
runtime: 812 events counted, 0 lost
wait: 798 events counted, 0 lost
page: 403 events counted, 0 lost
block: 12 events counted, 0 lost
loss: drop=0 evict=0 overflow=0 (evict is a lower bound - an evicted-then-reinserted key looks alive)
page_alloc: cgroup 4521: 128/s
block_io: cgroup 4521: r12.3KB/s w4.1KB/s

$ zyclanium status
oQs-ZADC: attached (pins under /sys/fs/bpf/zyclanium)
maps: proc-keyed 1024 slots, cgroup-keyed 1024 slots, worst-case 1.5MB of the 67.1MB budget (sized for 8 CPUs)
events: offered=1024 submitted=1024 dropped=0
runtime: offers=812 overflow=0
wait: offers=798 overflow=0
schedstats: schedstats on
page: offers=403 overflow=0
block: offers=12 overflow=0
loss: drop=0 evict=<reader-session> overflow=0 (evict is the running reader's lower-bound count; the tick footer reports it live)
loss certificate: no drops
```

## Why zyclanium?

Because `ps` walks `/proc` after the fact, and `top` polls a
snapshot - neither sees what the kernel actually did. zyclanium
subscribes to the kernel's own announcements - the exec/fork/exit
lifecycle tracepoints and the `sched_stat_runtime` /
`sched_stat_wait` / `mm_page_alloc` / `block_bio_queue` stat
lanes - and renders them as they happen, through a pure eBPF
datapath with no daemon, no polling, and no sampling window to
miss events between.

zyclanium is the successor of
[lyvoxa](https://github.com/oxyzenQ/lyvoxa) (archived): the same
read-only posture, rebuilt on a pure-Rust eBPF core, carrying the
architecture and eBPF engine **oQs-ZADC** (Zenlysium Adaptive
Dynamic Curiosity).

### What zyclanium actually does today

The current build has an end-to-end seven-program eBPF oQs-ZADC:

- `sudo zyclanium attach` - load the embedded eBPF object, attach
  the tracepoints, pin programs, links, and maps under
  /sys/fs/bpf/zyclanium/, chown the pins to the invoking user,
  exit. nothing stays resident. it also ensures
  kernel.sched_schedstats=1 (the WAIT lane's gate: the report
  names the action, the old value is recorded, and detach
  restores it; a failed write says so loudly and attach still
  succeeds).
- `zyclanium` - the default run: the per-task stat table (PID,
  CPU%, RUNTIME(ms), WAIT(ms), COMM) every `--realtime` seconds,
  with the per-cgroup page-allocation and block-I/O rate lines and
  the honesty footer; on a terminal it is the interactive
  viewport instead (alternate screen; a header of host gauges -
  cpu, mem, load, runqueue, the page-alloc and block-io rates and
  the loss line; the tree as a tree-table; a footer carrying the
  loss certificate, the schedstats verdict, the theme and the
  keys; t / arrows / q). `-v` adds the lifecycle stream
  (exec/fork/exit) after each tick of the piped table. Needs the
  oQs-ZADC attached. Ctrl-C stops (exit 130).
- `sudo zyclanium detach` - unpin everything; the link pins go
  first so an interrupted cleanup leaves a detached probe, never a
  half-attached one.
- `zyclanium doctor` - the environment verdicts (kernel floor, BTF,
  bpffs, privileges) and this binary's build facts; refuses to
  guess.
- `zyclanium status` - oQs-ZADC/pin state, the map-sizing report, the
  event counters (offered/submitted/dropped), the four stat lanes,
  and the loss certificate, all read from the pinned maps.
- `zyclanium -V`, `--help`, `sig`, `--print-json` on the one-shot
  commands above.
- `zyclanium --check-update` - the Update Check report against the
  GitHub release record: current, latest, up to date or update
  available. The fetch is the system's `curl` (the binary carries
  no TLS stack of its own); refuses as root; at most one exchange
  per hour per user (inside the window the report says
  `throttled`); an answer that is not a release exits 1 and names
  the reason rather than guessing a version.
- `zyclanium --reset-terminal` - the emergency 5-layer terminal
  recovery for a terminal a dead TUI left broken.
- `./scripts/build.sh package` - the release package lane: build
  under the HEAD commit's SOURCE_DATE_EPOCH, prove the eBPF
  object's two-route byte-identity, stage the flat tarball (binary +
  LICENSE + README + proof pack), write SHA-512 + SHAKE256
  checksums, detach-sign with GPG when key material exists
  (checksums-only otherwise, never a silent skip), self-verify the
  extraction. one recipe, two entry points (local and CI).

The vision-tree renderer, table view, diff renderer (zero
I/O on idle frames), the color engine (oklab, one 24-bit paint),
and all five framework layouts render and are unit-pinned;
`show-process <PID>` and `show-cgroup <ID>` run their focused
passes (dead targets refuse loudly), `list-available-cgroups`
lists the host's cgroup v2 tree. the interactive terminal loop
runs on a TTY: the alternate screen is entered and cleared before
frame 0, the first tick and the host sampler's first read precede
it (the gauges are real on the first frame - only the cpu deltas
dash until the first tick), raw mode keeps Ctrl-C and Ctrl-Z
working (q quits with
0; Ctrl-C, SIGTERM, SIGHUP leave with 128 + signal), the shell's
screen and termios come back on every exit path (a panic or a
second signal included), a second session on the same terminal is
refused by pid, a resize repaints whole - all of it proven byte
for byte by the pty capture battery; a pipe keeps the byte-clean
default.

### What makes zyclanium sharp

- **pure eBPF, no daemon** - the oQs-ZADC is a kernel tracepoint; the
  binary itself exits after attach. nothing polls, nothing sleeps,
  nothing leaks into your process table.
- **read-only by law** - zyclanium observes. it never enforces, never
  shapes, never drops anything. the never-be charter below is a
  contract, not a mood.
- **the map estate sizes itself from the host** - nproc-driven
  per-CPU fan-out, memory-capped, no hardcoded core limit: a larger
  machine gets a bigger engine, not a failure.
- **a loss certificate, not a shrug** - when the kernel had to drop
  (ringbuf reserve failure), `status` says so with the counter. a
  monitor that silently undercounts is worse than none.
- **five theme frameworks, eight palettes, two independent axes** -
  `--theme-framework` picks the bones (`oQs-cosmic` is the default;
  `oQs`, `spaceship`, `focus` and `cyberblade` complete the set) and
  `--theme-colors` the skin (`oQs` is the default); `f` and `t` cycle
  them in-session and one axis never resets the other. every layout
  is terminal cells and ANSI - no GPU, no images, no config file.
- **the skinny diet** - aya, libc, nix. no serde, no clap, no tokio,
  no async runtime, no JSON crate: the dependency surface is the
  attack surface, and it stays auditable by one person in one
  afternoon.

### Dependency policy (supply chain)

The direct dependency set is pinned in `Cargo.lock` and audited by
`cargo deny` on every push (licenses, advisories, sources). The
policy: pure-Rust over C bindings where the ecosystem allows,
hand-rolled over framework when the framework's surface exceeds
the need (the CLI parser and the JSON writer are both hand-rolled -
zero-parse, zero-panic by construction), and every new dependency
must justify its entire transitive tree. The banned list (serde,
tokio, clap, crossterm, ratatui, ...) is enforced by a gate
(`scripts/gates/check-dep-bans.sh`) and deny.toml, not by memory.

### vs traditional tools

| | ps / top / htop | zyclanium |
|---|---|---|
| how it sees | walks /proc after the fact | the kernel's own announcements, live |
| what it costs | polling, every interval | a tracepoint + a ringbuf (zero while idle) |
| resident | your terminal, forever | nothing - attach exits, the stream opens when you ask |
| misses events | between polls | only if the ringbuf overflows - and then the loss certificate says so |
| scope today | full process table | the stat table + the lifecycle stream, seven programs, honest refusals for the rest |

## Quick Start

### Requirements

- Linux, kernel **5.15 or newer** (the tracepoint floor; `doctor`
  names the violation honestly on older hosts)
- BTF at `/sys/kernel/btf/vmlinux` (every modern distro ships it)
- `bpffs` mounted at `/sys/fs/bpf` (systemd distros do by default)
- root for `attach`/`detach` only; the stream, `status`, `doctor`
  stay rootless
- Rust 1.101.0 (the pinned stable - the minimum and the default) +
  the dated nightly eBPF
  toolchain to build from source
- output packages are amd64-v3 native musl (no glibc/GNU); local
  builds may also target x86-64-v4; arm64 is not built (yet)

### Install from a release

The release lane runs on a `v*` tag and creates the GitHub release
with generated notes; no release is published yet - `v2.0.0-alpha.1`
is tagged, its GitHub release page is the owner's pending step.
Once it is there:

```bash
# fetch the release tarball + its checksums from the releases page
sha512sum -c zyclanium-v2.0.0-alpha.1-linux-amd64-v3-musl.tar.gz.sha512sum
tar -xzf zyclanium-v2.0.0-alpha.1-linux-amd64-v3-musl.tar.gz
./zyclanium doctor            # every verdict must be evidence-named
# user install
install -Dm755 zyclanium ~/.local/bin/zyclanium
# or: sudo install -Dm755 zyclanium /usr/local/bin/zyclanium
```

The flat tarball carries the static musl binary (runs on any
amd64 Linux with the x86-64-v3 baseline and kernel 5.15+),
LICENSE, README.md, and `proof/` - the package manifest (git
sha, SOURCE_DATE_EPOCH, toolchain pins, binary sha512, the eBPF
object sha256), the claims ledger, and the two-route byte-identity
record. See [Release Verification](#release-verification).

### Install from crates.io

`2.0.0-alpha.1` is on the registry (the owner's hand,
2026-12-26). It is a pre-release, so the version is named:

```bash
cargo install zyclanium --locked --version 2.0.0-alpha.1
```

A registry install carries no eBPF toolchain requirement: the
build embeds the tracked `ebpf-prebuilt/` object and verifies its
manifest pins before anything is compiled in. The package ships the
build and nothing else (`publish = true`, an include list); the
readiness lane (`.github/workflows/crates-io.yml`) runs
`cargo publish --dry-run --locked` on every `v*` tag and never
uploads - publication is owner-owned and manual, the steps in
[PUBLISH-CHECKLIST.md](PUBLISH-CHECKLIST.md).

### Install from source

```bash
git clone https://github.com/oxyzenQ-systems/zyclanium.git
cd zyclanium

# One-time host setup: the dated nightly pin from
# ebpf/rust-toolchain.toml + bpf-linker 0.11.1 prebuilt into
# ~/.local/bin (no sudo, no system LLVM) + the PATH fix
./scripts/dev/bootstrap-ebpf.sh

# the release build (the BPF object is built pure-Rust, aya-ebpf
# nested nightly build in build.rs, and embedded into the binary)
cargo build --release --locked --target x86_64-unknown-linux-musl

# the personal install lane (build + ~/.local/bin)
./scripts/package/install-on-my-machine.sh

# the full package lane (build + proof + tarball + checksums)
./scripts/build.sh package
```

The full orchestrator: `./scripts/build.sh check-all` (fmt, clippy
both lanes, tests both lanes, the musl release build - the strict
2-minute local cap), `build`, `test`, `clean`, `fmt`, `package`,
`miri` (and `miri-status`).

### Usage

```bash
sudo zyclanium attach          # plant the oQs-ZADC (pins + link, exits)
zyclanium                     # the viewport on a TTY (q / Ctrl-C), the table on a pipe
sudo zyclanium detach         # sweep every pin, verify clean
zyclanium status              # oQs-ZADC state, counter, loss certificate
zyclanium doctor              # can this host run the oQs-ZADC? evidence-named
zyclanium sig                 # the depth-matrix self-check (six depths)
zyclanium sig --expect-b3 <hash>  # against the release's published hash
zyclanium --print-json status # the one-shot commands speak JSON
zyclanium -V                  # the version report: build, signature, depth-matrix
zyclanium --reset-terminal    # the 5-layer emergency rescue
zyclanium show-process 1     # the subtree under one pid
zyclanium list-available-cgroups   # the live cgroup ids and paths
```

every command of the grammar answers with real work. the refusals
that remain are conditions, not placeholders: a dead pid, a cgroup
id that is live nowhere, a host with no cgroup v2 hierarchy, a
detached oQs-ZADC, or a missing kernel capability - each names its
reason and exits 1.

## The Event Line (formats)

The default run's table is the tick contract: one header row, one
row per tracked task (capped at the top 20), then the honesty
footer (the four lanes' verdicts plus the loss line) and the two
per-cgroup rate lines. The `-v` lifecycle stream rides one line
per event after each tick, column-padded:

```text
exec: 1834      1834      4521               alacritty
```

The JSON lane (`--print-json`) is hand-rolled (no serde): one
sorted-key JSON object per one-shot command (`status`, `doctor`,
`sig`, `show-process`, `show-cgroup`, `list-available-cgroups`,
`--check-update`) and, for the default run, one `snapshot` object
for one interval - then it exits, never the TUI. A refusal under the flag is a JSON error object carrying the
error's own exit code. The shapes are pinned byte for byte by
tests and shown in [docs/USAGE.md](docs/USAGE.md), told once
there.

## Limitations (honest)

- **the oQs-ZADC is seven programs on seven tracepoints** - the
  exec/fork/exit lifecycle ring plus the four stat lanes (runtime,
  wait, page-alloc, block-io). anything beyond that is listed in
  the claims ledger as pending, never claimed by the binary.
- **the kernel floor is 5.15** - `doctor` fails loudly on older
  hosts instead of guessing.
- **the kernel witness matrix covers three kernels, not every
  kernel** - the battery is recorded on 5.15.0-25, 6.8.0-31 and
  7.4.0-070400 in
  [docs/CROSS_DISTRO_RESULTS.md](docs/CROSS_DISTRO_RESULTS.md);
  other kernels are untested until a run lands there.
- **reproducibility, exactly as proven** - the release tarball
  builds byte-identical from two clean package runs of one commit
  at two checkout paths under two cargo homes (the reproducible
  lane, every push: object, binary and tarball `cmp` clean). The
  release profile trims paths (`trim-paths = "object"`, stable
  since Rust 1.101.0), so no cargo registry or checkout path
  reaches the binary - the same law the eBPF object rides.
- **no enforcement, ever** - see the never-be charter. if you need
  a limiter today, that is zyntralium's job, not this tool's.

### The nightly eBPF toolchain (honest)

The eBPF side builds on a dated nightly (`nightly-2026-09-18`)
because `bpf-linker` needs `-Z build-std=core` - the same trade
every pure-Rust eBPF project makes. The user-space binary builds
on pinned stable 1.101.0 and embeds the pre-validated object, so a
release consumer never touches nightly. `bootstrap-ebpf.sh` sets
the whole ladder up in one rootless run, and the toolchain pins
are held in sync by a gate, not by memory.

## Safety Features

- **read-only datapath** - the probe observes a scheduler
  tracepoint; it holds no path that writes, drops, or redirects
  anything.
- **clean teardown law** - `detach` removes the link pins first,
  so an interrupted sweep leaves a detached probe, never a
  half-attached one; postconditions are verified, not assumed.
- **the loss certificate** - a ringbuf reserve failure is counted
  in the kernel map and reported by `status`: the monitor never
  undercounts silently.
- **pins chowned to the invoking user** - after attach, the maps
  are readable without root by the user who planted the oQs-ZADC, and
  nobody else.
- **doctor refuses to guess** - every capability/kernel/BTF
  verdict names its evidence; an incapable host is told it is
  incapable, in the family's diagnostics report (the BUILD block,
  the verdict rows, the warnings).

## Architecture

The tree is the architecture, and every layer is the boring one:

```text
ebpf/            the pure-Rust datapath (aya-ebpf, no_std, dated
                 nightly, its own Cargo.lock) - seven tracepoint
                 programs (the exec/fork/exit lifecycle ring +
                 runtime/wait/page-alloc/block-io stat lanes),
                 the per-CPU stat maps and the loss counters
build.rs         drives the nested nightly cross-compile hermeti-
                 cally (the parent's rustflags can never leak in)
                 and embeds the validated object into the binary
ebpf-prebuilt/   the maintainer-built eBPF object + its provenance
                 manifest: what a registry tarball ships; a checkout
                 builds the object from source (the package lane
                 proves the two routes byte-identical) and the
                 prebuilt object is the opt-in
                 (ZYCLANIUM_USE_PREBUILT_EBPF=1)
src/cli          the hand-rolled parser (no clap): mod.rs, the
                 whole grammar, and suggest.rs, the near-miss tip
src/commands     attach/detach/run/status/doctor/sig, the focused
                 views, the cgroup v2 listing
src/ebpf         the loader: parse the embedded object, load,
                 attach, pin - or sweep and exit on any failure
src/json         the hand-rolled writer (no serde)
src/theme        8 palettes, 5 frameworks (the render stack)
```

The full story: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). The
claims discipline:
[docs/CLAIMS_VERIFICATION.md](docs/CLAIMS_VERIFICATION.md) - every
"verified" row names the command that proves it.

## Philosophy

**Natural growth, No marketing, No hype.**

zyclanium is not a toy and not a campaign. It grows the way
infrastructure does: by being useful enough to keep, found by people who
were looking for exactly this, and passed on by the people who run it
daily. There are no campaigns, no growth tricks, no inflated claims.

### What zyclanium IS

A monitor that tells the truth about what it sees, sized by the
machine it runs on, built from a dependency set one person can
audit, released with its proof riding along. Professional-grade
means boring: no daemon, no guessing, no silent loss, no claim
without a command behind it.

### What zyclanium will NEVER be - the never-be charter

Permanent refusals, not TODOs:

- never kill, renice, signal, or otherwise control processes
- never write to anything the kernel owns, save the one
  owner-ordered exception the attach entry names
  (kernel.sched_schedstats=1 ensured on attach, the recorded value
  restored on detach, both reported on the verdict line); no
  sched_setscheduler, no setrlimit, no ptrace writes
- never monitor or police the network (that belongs to zyntralium)
- never touch the GPU (no GPU counters, no GPU awareness)
- never run as a daemon, background service, or systemd unit
- never read a config file; CLI flags only
- never depend on serde, tokio, clap, crossterm, ratatui, or any
  crate from the banned list (deny.toml); if it can be slim, it
  is slim

the lowercase law: the name is always `zyclanium` - in code, docs,
CLI output, -V, the TUI. `oQs-ZADC` is a proper identifier
and keeps its spelling. see [docs/RULES.md](docs/RULES.md).

### On theft and the value that outlasts it

The identity of this repository is carried in
[GENESIS.md](GENESIS.md) and the [IP-EVIDENCE/](IP-EVIDENCE/README.md)
manifests - every file hashed, every provenance commit anchored,
the public record timestamped. Code can be copied; the provenance
chain cannot. See [TRADEMARK.md](TRADEMARK.md).

### Stable API

The CLI surface is owner-owned: `zyclanium`, `attach`, `detach`,
`status`, `doctor`, `sig`, `-V`, `--print-json`,
`--reset-terminal`, and `--check-update`; flags may be added, never
silently redefined.
The repository has the `v2.0.0-alpha.1` tag and the registry has
the matching crate; the claims ledger records the current proof
status.

### Release channels

One channel: tagged releases off `main`, built by the same
one-recipe package lane locally and in CI, shipped with checksums
(SHA-512 + SHAKE256) and a detached GPG signature when the signing
key is configured. No rolling, no nightly channel, no channel
nobody asked for.

## Branches

`main` is the only branch. Releases are tags the owner cuts;
history is linear (rebase, no merge commits).

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) and the
[laws](docs/RULES.md) first. Every pull request passes the CLA/DCO
acceptance gate (`Signed-off-by` on every commit, or the agreeing
comment CLA.md names - the lane enforces it, exemptions are
deliberate and documented), the wholesale gates, and the full CI
set. One task, one commit, the message law enforced at commit time
by the commit-msg hook.

## Security

Report privately per [SECURITY.md](SECURITY.md). The dependency
set is audited every push (cargo deny: licenses, advisories,
sources); the eBPF datapath is read-only by construction.

## Documentation

- [docs/USAGE.md](docs/USAGE.md) - the CLI surface, the JSON
  shapes, the package lane
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) - the tree, the
  layers, the laws behind them
- [docs/RULES.md](docs/RULES.md) - the laws (structure, caps,
  pins, discipline, honesty)
- [docs/CLAIMS_VERIFICATION.md](docs/CLAIMS_VERIFICATION.md) -
  the claims ledger: verified / pending / not claimed
- [docs/PHILOSOPHY.md](docs/PHILOSOPHY.md) - the never-be charter
  and why boring wins
- [docs/KERNEL_COMPATIBILITY.md](docs/KERNEL_COMPATIBILITY.md) -
  the floor and what each kernel needs
- [docs/VERIFY_RELEASE.md](docs/VERIFY_RELEASE.md) - the release
  verification recipe
- [docs/CROSS_DISTRO_RESULTS.md](docs/CROSS_DISTRO_RESULTS.md) -
  the recorded multi-kernel matrix (three KVM witnesses and the
  hosted runner; no row exists until a real run records it)
- [docs/SAFETY_ANALYSIS.md](docs/SAFETY_ANALYSIS.md) - what the
  datapath can and cannot touch
- [CHANGELOG.md](CHANGELOG.md) - told once, per milestone

Lineage, told once here: predecessor
[lyvoxa](https://github.com/oxyzenQ/lyvoxa) (archived); sibling
references (structure and pipeline discipline, no code copied for
the monitor core):
[zyntralium](https://github.com/oxyzenQ-systems/zyntralium),
[zylaxion](https://github.com/oxyzenQ-systems/zylaxion),
[zejtron](https://github.com/oxyzenQ/zejtron).

## Test Results

The proof set spans the repository's CI workflows:
fmt + clippy `-D warnings` on both feature lanes, `-D warnings`
on every cargo build and test through `.cargo/config.toml` (a
compiler warning is a failed build on every lane), the unit and
integration suites, the musl release build, the eBPF object
byte-identity between the two build routes, the reproducible
lane's two-path proof (object, binary and release tarball `cmp`
clean), the wholesale gate family, and the rootless
supermassive harness (6 checks). The deeper proof lanes ride the
same estate: Miri UB verification of the pure families (164 tests
under the interpreter, 9 families), the fuzz regression net over the three
pure cores (the comm renderer, the JSON escaper, the CLI parser -
it found and fixed two real terminal-safety gaps in its first
session), the resource contract (cold start, peak RSS, run-to-run
RSS stability, throughput - RRC-VERDICT on the runner kernel), the netrunner
critical-usage simulation (the live attach, the canary's exec and
the two block-I/O rows as root; the refusal direction as
non-root), and the alpine + container
E2E surfaces. Rootless jobs report the live-attach skip honestly;
the KVM witness lane records attach, stream, and detach on three
kernel generations (docs/CROSS_DISTRO_RESULTS.md). The claims ledger above is the
single source of truth for what is proven, where, and by what
command.

## Release Verification

```bash
# the checksum contract (SHA-512 + SHAKE256 sidecars)
sha512sum -c zyclanium-v2.0.0-alpha.1-linux-amd64-v3-musl.tar.gz.sha512sum
# the provenance: git sha, SOURCE_DATE_EPOCH, toolchain pins, digests
tar -xOf zyclanium-v2.0.0-alpha.1-linux-amd64-v3-musl.tar.gz proof/package-manifest.toml
# the published-hash witness: the binary compares its own image
# against the manifest's binary_b3 (a patched binary: TAMPERED, exit 1)
zyclanium sig --expect-b3 "$(sed -n 's/^binary_b3 = "\(.*\)"$/\1/p' proof/package-manifest.toml)"
# the detached GPG signature (when the signing key is configured)
gpg --verify zyclanium-v2.0.0-alpha.1-linux-amd64-v3-musl.tar.gz.asc
```

The full recipe, including the package lane's own in-band proof
(the two-route byte-identity, the member tripwire, the extraction
self-verification):
[docs/VERIFY_RELEASE.md](docs/VERIFY_RELEASE.md).

## The oQs-ZADC arc - the engine of zyclanium

The architecture names it: `oQs-ZADC` (Zenlysium Adaptive
Dynamic Curiosity) - the identifier lives here in the design docs, while
`-V` carries the estate's provenance lines (the Signature claim and
the Depth-matrix status; the retired Architecture line moved its
story into the Signature line, the sibling contract). The engine
does not chase processes around `/proc`; it sits where the kernel
itself must announce every process it admits, and it listens. The
curiosity is bounded - the map estate sizes itself from the host's
own shape (nproc-driven fan-out, memory-capped), so the same engine
is small on a laptop and large on a 128-core box, by construction
rather than by tuning. The design target is stated honestly: no
hardcoded limit, bounded by memory, resolution reported by `doctor`
and `status` - "100 million cores / trillions of events" is the
design goal of the adaptive engine, not a tested claim; no such
machine exists to test on, and the claims ledger never pretends
otherwise. The vision-tree renderer grows from this root: the
seven-program oQs-ZADC, the stat estate, and one ledger. Every
later milestone keeps the two invariants the arc was built on:
read-only forever, and no silent loss - the loss certificate is
the engine's own honesty about what it could not hold.

## The byte-identity proof - the reproducibility claim

What the current build measures on every package build and
every CI run: the eBPF object built through the nested route
(build.rs driving the dated nightly) and the same object built
through the direct route (`cd ebpf && cargo build --release`)
produce **identical bytes** - cmp clean, sha256 recorded in the
package manifest. The nested build is hermetic (the parent's
rustflags can never shadow the ebpf crate's own), which is what
makes the identity a proof rather than a coincidence. Since
night-focus-6 the identity also holds across machines: rustc used
to embed absolute host paths (the cargo registry, the build-std
sources, the checkout) in the object's debug info and BTF, so one
source built objects of different sizes on two machines; the ebpf
crate trims them now, the integration suite refuses a surviving
host path, and two checkouts at different paths build the same
bytes. The release tarball is the next tier, proven since the same
pass: the recipe builds the archive from sorted members with the
commit's mtime and normalized owners and modes through `gzip -n`, so
two package runs of one commit at two checkout paths produce the
same tarball bytes (rehearsed end to end on one tree: both legs one
sha256; the reproducible lane repeats it on every push, comparing
object, binary and tarball). The third tier closed with
night-cybermaster-3: the release profile trims paths
(`trim-paths = "object"`, stable since Rust 1.101.0 - the law the
ebpf crate already rides), so the root binary carries no cargo
registry or checkout path (its registry-path panic-location
strings: 45 before the change, 0 after), and the lane's second leg
builds under its own cargo home - two package runs, two checkout
paths, two cargo homes, one sha256 for the object, the binary and
the tarball.

## Support

Built and maintained independently by **rezky_nightky (oxyzenQ)**.
If this project helped you, you can support future maintenance
here:

[![Support on Open Collective](https://img.shields.io/badge/Open%20Collective-support-A855F7?style=flat-square&logo=opencollective&logoColor=white&labelColor=111827)](https://opencollective.com/oxyzenQ-systems)

### The Oxyzen public policy on money

Open Collective is the single financial-support channel; Proton
Mail is the single business-and-licensing channel. There is no
public crypto donation address, and none will be published in
this repository. If you want to donate in cryptocurrency or buy a
license, contact [oxyzenQ@proton.me](mailto:oxyzenQ@proton.me) and
the payment path is arranged directly with you - never through a
published address. Support is optional. The project remains
open-source.

## Commercial Licensing

zyclanium is AGPL-3.0 — free forever for personal, hobby, and
open-source use. Shipping it in a commercial product, or running it
inside a business without opening your own source, needs the
commercial license
([COMMERCIAL_LICENSE.md](COMMERCIAL_LICENSE.md)):

| Tier | Price | Target |
|---|---|---|
| Personal | Free (AGPL-3.0) | Hobby, personal, non-commercial, open-source contributions |
| Professional | $1,899/year | Solo devs, freelancers, revenue under $100K/year |
| Business | $9,999/year | Startups, SMBs, revenue $100K to $10M/year |
| Enterprise Internal | $49,999/year | Enterprise revenue over $10M/year, internal use only, NO redistribution |
| OEM / Redistribution | $99,999/year OR $169,999 one-time + $34,000/year maintenance | Embedding or reselling in a shipped product; redistribution rights |

Pricing is USD-pegged from **$1,899/year** (the Professional tier);
settlement is **crypto-only**, arranged privately by email per
transaction — write to
[oxyzenQ@proton.me](mailto:oxyzenQ@proton.me). The Individual
tier was retired in the 2026-11-10 revision; any Individual-tier
customer who bought before that revision is grandfathered at their
purchased price for the term they bought. Tiers are self-declared in good faith;
misrepresenting revenue to underpay is a breach of the license
terms. **Unauthorized use is theft.**

## Intellectual Property & Trademark

Copyright (c) 2025-2027 rezky_nightky (oxyzenQ). AGPL-3.0-only, or
the zyclanium commercial license
([COMMERCIAL_LICENSE.md](COMMERCIAL_LICENSE.md)) - you choose the
door; they are alternatives, not additions. The name, the brand
identity, and the public provenance record
([GENESIS.md](GENESIS.md), [IP-EVIDENCE/](IP-EVIDENCE/README.md)) are
protected per [TRADEMARK.md](TRADEMARK.md) and [NOTICE](NOTICE).
