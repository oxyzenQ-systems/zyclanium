<!--
  SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
  SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
-->

# Contributing to zyclanium

Thank you for your interest in contributing to zyclanium! This document covers
the build process, project structure, and coding standards.

## Code of Conduct

Participation in every project space (issues, pull requests, discussions)
rides on the [Code of Conduct](CODE_OF_CONDUCT.md) — the estate runs on
precision and honest discussion, and the short version of its standards is
"boring and serious": report anything abusive to
[oxyzenQ@proton.me](mailto:oxyzenQ@proton.me). The channel map — which
inbox owns what, and the solicitations the estate declines by design —
lives once in [PUBLICATION_POLICY.md](PUBLICATION_POLICY.md).

## Contributor License Agreement

zyclanium is dual-licensed (AGPL-3.0-only + Commercial), so contributions
ride on the [Contributor License Agreement](CLA.md): it grants the
Owner the right to relicense your Contribution — including into the
commercial lane — while you keep full copyright of your own work.
There is no separate document to sign: the DCO-style `Signed-off-by:`
line is the acceptance. Sign every commit with `git commit -s` (the
flag appends the line from your configured git identity), or comment
`I have read the CLA and I agree` on the pull request. A CI gate
enforces the acceptance on every pull request (the failing check
names the fix; CLA.md section 6 documents the exemptions). The full
terms and the acceptance options live in [CLA.md](CLA.md).

## Prerequisites

- Rust 1.101.0+ (the minimum and the default, pinned in `rust-toolchain.toml`)
- The eBPF nightly pin + bpf-linker 0.11.1 — one-time, one command:
  `./scripts/dev/bootstrap-ebpf.sh` (idempotent: a satisfied bootstrap
  answers `prerequisites ready` in seconds; it takes no arguments)
- A kernel that can run zyclanium — the requirement line and the full
  compatibility matrix live once in
  [docs/KERNEL_COMPATIBILITY.md](docs/KERNEL_COMPATIBILITY.md)

## Build

The build commands (plain release, the pro-native host aliases, and
the arch-baseline release aliases) live once in the README —
[Install from source](README.md#install-from-source),
[Install from crates.io](README.md#install-from-cratesio), and
[The byte-identity proof](README.md#the-byte-identity-proof---the-reproducibility-claim) —
the same commands apply for contributors. One contributor-specific
note: the config-injected `-C target-cpu=x86-64-v3` flag (the musl
target config; the v4 alias builds on a v4-capable host) tunes the
HOST binary only (build.rs strips the parent rustflags from the
nested eBPF build), so bpfel objects stay identical no matter
which profile built them.

Since NIGHT-ask-2 the `ebpf` feature is the DEFAULT (a plain
`cargo install zyclanium` must land the full build), so a plain
`cargo build` / `cargo test` in a git checkout needs the eBPF
toolchain from Prerequisites above. The dormant quick lane — the
stable-toolchain binary with the eBPF surfaces disabled — is the
explicit opt-out: `cargo build --no-default-features`. Both lanes
are tested locally by `./scripts/build.sh check-all` and again in
CI. A tree that HAS the ebpf/ sources
always builds them from source: the ebpf-prebuilt/ objects stage
only for registry tarballs, never as a silent local substitute.

## Project Structure

```
src/
  main.rs              — entry point (the ONLY Rust file at src/ root;
                         every other module lives in a directory — the
                         source-root law, gate-enforced)
  cli/
    mod.rs, suggest.rs — the hand-rolled CLI surface: argument grammar,
                         flags, subcommands, validation (no clap; the
                         parser is exact and unit-tested) and the
                         near-miss suggester behind "did you mean"
  commands/
    mod.rs             — dispatch: argv to command
    run.rs             — the default run: the stat table, or the
                         interactive viewport on a terminal; -v appends
                         the lifecycle stream after each tick
    status.rs          — pin state, counters, loss certificate
    doctor.rs          — the diagnostics report: the BUILD block, the
                         kernel / BTF / bpffs / privilege / eBPF /
                         oQs-ZADC / schedstats / map-sizing rows, the
                         warnings (refuses to guess; every verdict names
                         its evidence)
    sig.rs             — the depth-matrix self-check (provenance and
                         signature report)
    focused.rs         — show-process <PID> and show-cgroup <ID>
    cgroups.rs         — list-available-cgroups (the cgroup v2 walk)
  ebpf/
    mod.rs             — userspace eBPF lane: pin directory contract,
                         kernel floor probe, lane stamp; re-exports
    event.rs           — the shared event record (#[repr(C)] twin of the
                         kernel-side struct; #[path]-shared with the
                         ebpf crate so both sides compile the same bytes)
    loader/mod.rs      — load, attach, pin, sweep and the ring reader
                         (open by pin, drain, loss accounting; chown of
                         the pins to the invoking user, fail protocol)
    runtime.rs         — the runtime stat lane: the userspace aggregator
                         over the pinned per-CPU map
    schedstats.rs      — the kernel.sched_schedstats knob's write lane
    page.rs            — the cgroup-rate lanes (page allocation, block
                         I/O): the per-cgroup aggregation
    sizing.rs          — the ZX11 sizing law (the budget and the
                         nproc-driven fan-out)
    render.rs          — the stat-lane renderers: the table and the
                         honesty footer
    prebuilt.rs        — the ebpf-prebuilt/ lane's reader: the manifest
                         parser, the ebpf/ tree pin, the parity tests
                         (and the ignored writer test behind
                         scripts/release/refresh-prebuilt.sh)
  json/
    mod.rs, writer.rs  — the hand-rolled JSON writer (no serde; sorted
                         keys, exact escaping, tested)
    escape.rs          — the pure string-escape core the fuzz target
                         path-includes
  info/
    mod.rs, build.rs   — -V: the version report (name, version,
                         description, build facts, license, source)
    signature.rs, provenance.rs, commit_sig.rs — the depth-matrix
                         signature and its masked provenance layers
    help.rs, help/blocks.rs — the help authority: --help and every
                         command door render from one data set
  output/
    mod.rs             — the ink tiers: the branded escape sequences
    capability.rs      — the terminal capability ladder (environment
                         detection, NO_COLOR)
  theme/
    mod.rs, colors.rs, framework.rs — 8 color palettes (the oklab
                         engine) and 5 layout frameworks
  terminal/
    mod.rs, raw.rs, screen.rs, lifecycle.rs, owner.rs, signal.rs,
    reset.rs           — termios raw mode, ANSI screen management, the
                         per-tty writer lock, signal and panic recovery,
                         the 5-layer rescue
  update/
    mod.rs             — the --check-update command and its reports
    fetch.rs           — the curl exchange (the binary carries no TLS
                         stack of its own)
    cooldown.rs        — the hourly swarm bound
    version.rs         — release-version parsing and comparison
  tui/
    mod.rs, session.rs, stats.rs, line.rs, render.rs, view_table.rs,
    view_tree.rs, overlay.rs, spire.rs, burst.rs, cosmic/, pty_capture/
                       — the interactive viewport (event loop, host
                         gauges, table and tree renderers, floating
                         windows, the header deck) and the pty capture
                         battery its terminal laws are proven by
  test_alloc/
    mod.rs             — the test-build counting allocator behind the
                         allocation-free pins
  error/
    mod.rs             — the error type: every failure path names itself;
                         exit-code contract (0 ok, 1 runtime, 2 usage)
  util/
    mod.rs             — shared helpers: comm bytes to String (lossless,
                         control-character sanitized), SI formatting,
                         number parsing

ebpf/                  — the pure-Rust eBPF crate (aya-ebpf 0.3; the
                         detached-workspace discipline: the empty
                         [workspace] keeps it outside the root build
                         graph, its own dated nightly pin drives the
                         bpfel cross-build, build.rs nests the build
                         and embeds the object)
  ebpf/src/main.rs     — the seven-program tracepoint tap (lifecycle,
                         runtime, wait, page allocation, and block I/O)
  ebpf/bpfel-unknown-none.json — the repo-local target spec (atomic-cas
                         enabled, the lineage pin)
  ebpf/.cargo/config.toml — the bpfel build flags (build-std, cpu v3,
                         BTF debug info)

test/                  — the integration tree (unit tests otherwise
  integration/            live beside their modules)
    main.rs             — the one integration target: the entry that
                         declares the two modules below
    cli_battery.rs      — the built binary's CLI surface, rootless
    embedded_object.rs  — the eBPF object parsed under aya-obj
  info/signature_tests.rs — the #[path]-wired signature pin set
scripts/
  build.sh             — check-all orchestration (fmt + clippy + tests
                         + musl release build; the 2-minute local cap
                         is the owner rule, CI owns the heavy lifting)
  gate-keepers.sh      — the wholesale non-code gates (headers, perms,
                         emoji ban, language discipline, dep bans,
                         lowercase law, src-root law, the commit gates;
                         self-installs the commit-msg hook)
  setup.sh             — the lazy one-command pipeline (bootstrap +
                         release tier + self-test + hook wiring)
  gates/               — the individual gate scripts
  lib/
    miri.sh            — the Miri runner (audited families, stamp
                         contract; build.sh miri dispatches it)
    ux_palette.sh      — the shared brand palette (bash twin of the
                         CLI's color tiers)
  bench/
    resource-contract.sh, resource-contract.py — the resource contract
                         engine (cold start, RSS, leak slope,
                         throughput; RRC-VERDICT)
    tui-ab.py          — the viewport A/B bench
  netrunner/
    critical-sim.sh    — the critical-usage simulation (uid-adaptive:
                         live attach + canary as root, refusal
                         direction as non-root)
  tests/
    lane-expiry-family-test.sh — unit tests of the lane regex family
  ci/
    supplychain-verdict.sh — the RustSec sentinel (pre/post/verdict)
    cla-dco-gate.sh    — the CLA/DCO acceptance gate
    lane-janitor.sh, lane-expiry.sh, lane-watchdog.sh — the lane
                         hygiene trio
  dev/
    bootstrap-ebpf.sh  — rootless eBPF toolchain bootstrap (dated
                         nightly + bpf-linker 0.11.1; idempotent)
    install-bpf-linker.sh — the pinned static bpf-linker installer
    version-to.sh      — the version manager (census sibling scan,
                         two-speed lock heal, changelog ledger carry)
    update-deps.sh     — refreshes EVERY committed Cargo.lock
    generate-evidence-manifests.sh — the one writer of the evidence
                         manifest
    security-sweep.py  — the oQs-BW1 sentinel (pre/post/verdict)
    oqsbw1_probe.py, oqsbw1_resolve.py — the apt-mirror reachability
                         core and the failover resolver
  release/
    package-release.sh — the ONE package recipe (build, two-route proof,
                         tarball, checksums, signature, self-verify)
    refresh-prebuilt.sh — the ONE writer of the ebpf-prebuilt/ lane
                       (--check: the read-only parity verdict)
    wait-for-ci.sh     — the release lane's CI serialization
    generate-provenance-words.py — the masked provenance words
  package/
    install-on-my-machine.sh — the owner's one-click install (CPU
                         level detect, parity alias build, /usr/bin,
                         -V verify)
    uninstall.sh       — the uninstall twin (pins swept first)
  sandbox/
    rootfs-pack.py, sandbox-init.sh, zyclanium-sandbox.sh — the KVM
                         micro-kernel sandbox the kernel witnesses boot
  supermassive/
    test.py            — rootless unit, CLI, and static-gate harness;
    stress-scale.sh, legs/low.sh — the scale leg and the root battery
    surfaces/          — alpine-smoke.sh + container-e2e.sh (the
                         docker surfaces the CI lanes drive); the KVM
                         witness results are recorded in
                         docs/CROSS_DISTRO_RESULTS.md

fuzz/                  — the fuzz workspace (its own Cargo.toml; its
                         Cargo.lock is generated locally and untracked):
                         comm_render, json_escape, cli_parse - each
                         path-includes the src/ bytes the binary ships;
                         seeds/ are the committed anchors, the grown
                         corpus stays untracked
repos-for-ci/          — the tested apt mirror pool (oQs-BW1)

docs/                  — the documentation tree (RULES, ARCHITECTURE,
                         USAGE, KERNEL_COMPATIBILITY, SAFETY_ANALYSIS,
                         VERIFY_RELEASE, CLAIMS_VERIFICATION, ...)
assets/gpg/            — the maintainer's public signing key + pinned
                         fingerprint (no secrets, ever)
IP-EVIDENCE/           — provenance manifests (hashes only of files
                         that exist; the logo lineage ledger keeps the
                         superseded logo revisions provable at their
                         anchor commits; the owner-supplied logo and
                         signature are tracked, design lineage stays
                         pending until its source material is supplied)
.github/workflows/     — ci, gate-keepers, release, reproducible,
                         proofs, miri, fuzz, audit, codeql, docs-ci,
                         cla-dco, crates-io (dry-run only), lane-janitor,
                         maintenance, netrunner, resource-contract,
                         supermassive, supermassive-alpine,
                         supermassive-container,
                         supermassive-kernel-witnesses
```

Every workflow's display name carries the `oQs Guard - <lane>`
prefix (the family convention - the run list reads as one guarded
estate, never a pile of generic labels); the two proof lanes keep the
project prefix, `zyclanium - Fuzz` and `zyclanium - Proofs`.

## Coding Standards

1. **LOC limit**: at most 600 lines per `.rs` file (hard cap, owner rule —
   the `// LOC_EXEMPT:` marker is retired for Rust, an over-cap file is
   split into modules; enforced by `scripts/gates/check-loc.sh`, wired
   into `gate-keepers.sh` — the rule's home is
   [docs/RULES.md](docs/RULES.md#file-size))
2. **Copyright + SPDX**: every source, config, and doc file must carry,
   within its first 10 lines:

   ```
   SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
   SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
   ```

   (comments prefixed per language; `.md` uses HTML comments) — and
   exactly ONE `SPDX-License-Identifier` line per file
   (night-master-hardening-1: a second identifier in the window is
   parse ambiguity to every automated compliance scanner). Enforced by
   `scripts/gates/check-headers.sh`, which rejects a missing header, a
   wrong identifier, and a duplicate identifier alike.
3. **License**: AGPL-3.0-only
4. **Rust toolchain**: pinned to a concrete X.Y.Z in `rust-toolchain.toml`
   (never `stable` — dormant-mode policy). To bump, move the channel in
   `rust-toolchain.toml`, the `rust-version` floor in `Cargo.toml` and
   every `toolchain:` row in `.github/workflows/` to the same X.Y.Z, then
   re-run the docs that name the version; sync is enforced by
   `scripts/gates/check-rust-version-sync.sh` (the minimum must equal
   the default; `--self-test` walks the verdict matrix).
5. **No tc/nft/systemd-wrapper**: pure eBPF only on `main`
6. **Fail-safe**: BPF programs return 1 (allow) on every error path
7. **Byte units**: SI and uppercase (`KB`, `MB`, `GB`, the 1e3 ladder in
   `src/util/mod.rs`); a rate carries the `/s` suffix (`pages/s`,
   `1200/s`) and a slow cadence names its window (`pages/3s`)
8. **Dependency discipline** (NIGHT-hunt-6 supply-chain rule): every
   direct dependency needs live call sites and an entry in
   `docs/DEPENDENCY_AUDIT.md`; feature lists are trimmed to the modules
   actually used (explicit feature lists trimmed to the modules with
   call sites, see the `nix` entry in `Cargo.toml`); zero-call-site deps get
   removed, not kept "for later". No time crates — wall-clock math is
   the Hinnant civil-from-days algorithm in `build.rs` (chrono is
   banned in `deny.toml`; re-adding it fails CI). `deny.toml` runs the
   full feature graph (`all-features = true`), so the eBPF subtree is
   inside every advisories/licenses/bans check.
9. **English-only language**: comments, docs, script text, and string
   literals are pure English (chat may be mixed-language; committed
   artifacts never are). Non-Latin scripts appear only as
   marker-declared Unicode fixtures (`// NON_LATIN_FIXTURE:`); no
   Indonesian word appears at all. Two gates hold it, both run by
   gate-keepers (the CI Gate-keepers workflow runs the whole script
   wholesale): the emoji sweep (`scripts/gates/check-emoji.sh`, the
   zyntralium classes, the house style never flagged) and the
   language gate (`scripts/gates/check-language.sh`: non-Latin
   scripts with the marker as the one exemption, Indonesian
   vocabulary with none).

## Pre-commit

```bash
./scripts/build.sh check-all
./scripts/gate-keepers.sh
```

`build.sh check-all` runs the Rust-side gates: rustfmt --check, clippy
and the test suite on both lanes (full and dormant), and the musl
release build. The `-q` / `--quiet` option cuts the output down to the
essentials — per-check OK lines, warnings, failures, no banners — and is
the exact shape the CI "build.sh check-all -q" job runs: the gate CI
enforces and the gate the owner runs before a commit are one invocation,
so the two can never drift apart. The whole run is held to the owner's
2-minute cap; CI owns the heavy lifting. cargo-audit and cargo-deny are
not part of check-all — they ride their own lane (audit.yml) on
every push, every pull request, and a weekly schedule.

Tests are hermetic by contract (the night-peak-lts closure review's
CLAR-2): every color/term environment variable a test depends on is
pinned by the test itself — `env -i HOME=$HOME PATH=$PATH cargo
test` must pass, and the CI's does. If a test fails under your
shell's `NO_COLOR`/`CLICOLOR*`/`TERM` but passes under `env -i`,
that is the test's bug, not your environment's — fix the pin, never
the shell.

`gate-keepers.sh` runs the numbered non-code gate sections (the script
header is the living inventory): SPDX license headers (check-headers.sh),
the file permission guard (644 files, 755 executables), the repo-wide
emoji sweep, the dependency bans (check-dep-bans.sh), file naming case
(check-name-case.py), the src-root law (check-src-root.sh), the Rust
LOC cap (check-loc.sh), the toolchain-pin sync check and its verdict
matrix (check-rust-version-sync.sh, `--self-test`), signature assets (check-signature-assets.sh),
the script LOC cap (check-scripts-loc.sh), version parity
(check-version-parity.sh), README/license price parity
(check-readme-prices.sh), the actions-pin check (check-actions-pins.sh,
advisory in its default mode), the fuzz include law
(check-fuzz-includes.sh), the prebuilt eBPF parity gate
(check-prebuilt-parity.sh - the structural rows; the BLAKE3 rows ride
every cargo test), the branding law (check-branding-law.sh), the
doc-link law (check-doc-links.sh), the scale-claims law
(check-scale-claims.sh), the harness-reference law
(check-harness-refs.py), the commit-gate self-test
(check-commit-gate.sh --self-test: the verdict matrix plus the live
commit-msg hook rehearsals, both hook gates, in a fresh throwaway repository), the commit trailer gate
(check-commit-trailers.sh --self-test: the vendor-attribution
fixture matrix, then the commit scan - the tip, or every commit of
the push when the CI lane hands over the range; the wholesale arm
behind the hook), the tracked-names gate
(check-tracked-names.sh --self-test: force-added secret and junk
names are refused in scratch repositories, then the tracked tree is
swept - the second wall behind .gitignore), the CI runtime-caps law
(check-timeout-caps.py --self-test, then the estate's workflows:
every job capped, none below the floor or above its ceiling, no
schedule on a test lane), the
evidence manifest (check-evidence-manifest.sh - the manifest covers
the tree and the generator reproduces it), plus the syntax
sub-checks (bash -n over shell scripts, TOML and YAML parse
validation). The script's first run on a clone also self-installs
the commit-msg hook (git config core.hooksPath=.githooks, repo-local)
— from then on every commit executes scripts/gates/check-commit-gate.sh
with the message file git hands the hook (the message-law arm: the
`Internal research:` prefix, the maintainer sign-off, the language
law) and then scripts/gates/check-commit-trailers.sh (the
attribution law: a tool vendor's `Co-Authored-By:` line never rides
a commit; the owner's own `oQs-` agent and human co-authors pass).
Wire it right after a clone, before the first commit:

```bash
git config --local core.hooksPath .githooks
```

The Gate-keepers workflow (.github/workflows/gate-keepers.yml,
unfiltered — every push, docs-only included) runs the entire script
wholesale, so each section is enforced on every push.

The third contract is the supermassive proof lane
(.github/workflows/supermassive.yml): on every push to `main` and every
pull request the runner executes the same checks the owner runs
locally, unfiltered — the static gates (gate-keepers.sh), the full
test suite on both lanes, the CLI battery against the built binary,
and the attach smoke test, which is skipped and REPORTED when the
unprivileged runner cannot attach (a skip is never hidden). The
sibling lanes complete the span: supermassive-alpine.yml (the static
tripwire plus a smoke run inside a digest-pinned alpine rootfs),
supermassive-container.yml, and supermassive-kernel-witnesses.yml (the
KVM witness matrix over three kernel generations; the recorded
verdicts live in docs/CROSS_DISTRO_RESULTS.md).

The fourth contract is the release pipeline itself
(.github/workflows/release.yml): a `v*` tag push validates the tag
against Cargo.toml's package version before any compile cost is
spent, waits for the tagged commit's branch CI to be green
(scripts/release/wait-for-ci.sh), runs the one package recipe
(scripts/release/package-release.sh), and creates the GitHub release
from the asserted asset inventory. The toolchain contract covers BOTH
pin families: the stable pin and the dated eBPF nightly
(build.rs's EBPF_TOOLCHAIN const, ebpf/rust-toolchain.toml as the
authority), held in step by check-rust-version-sync.sh (a half-bumped
pin means CI installs one nightly while build.rs invokes another).
The signing contract: when the ZYCLANIUM_GPG_SEC secret is configured
the tarball is detached-signed with the maintainer key - the secret is
read by the one step that uses it and never enters GITHUB_ENV; without
it the release ships checksums-only, loudly - never a silent skip.

## Branch Strategy

The branch table lives once in the
[README](README.md#branches).

<!-- ZYCLANIUM-DISCLAIMER -->
<!--
  Documentation Disclaimer — read before relying on any data point.

  This document may contain stale data, hardcoded counts, or outdated
  file paths and symbol names. Maintainers update source code but may
  forget to sync every doc — perfect sync across every .md file is a
  known maintenance burden with diminishing returns.

  Source code (`src/**/*.rs`, `ebpf/src/**/*.rs`) is the single source of
  truth. Always cross-check against the actual source files before
  relying on any specific number (target count, LOC, rate bound),
  file path, function name, or config key.

  If you find a discrepancy, please open a PR — the doc is wrong, not
  the source.
-->
