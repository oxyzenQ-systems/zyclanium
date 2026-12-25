<!--
  SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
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
[oxyzenQ@proton.me](mailto:oxyzenQ@proton.me).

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

- Rust 1.98+ (pinned to a concrete version in `rust-toolchain.toml`)
- The eBPF nightly pin + bpf-linker 0.11.1 — one-time, one command:
  `./scripts/dev/bootstrap-ebpf.sh` (idempotent, and it self-repairs a
  damaged toolchain install; `--check` reports status only)
- A kernel that can run zyclanium — the requirement line and the full
  compatibility matrix live once in
  [docs/KERNEL_COMPATIBILITY.md](docs/KERNEL_COMPATIBILITY.md)

## Build

The build commands (plain release, the pro-native host aliases, and
the arch-baseline release aliases) live once in the README —
[Install from source](README.md#install-from-source),
[Install from source](README.md#install-from-source), and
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
explicit opt-out: `cargo build --no-default-features` (that is also
the lane `./scripts/build.sh check-all` tests locally; the
feature-on test lane runs in CI). A tree that HAS the ebpf/ sources
always builds them from source: the ebpf-prebuilt/ objects stage
only for registry tarballs, never as a silent local substitute.

## Project Structure

```
src/
  main.rs              — entry point (the ONLY Rust file at src/ root;
                         every other module lives in a directory — the
                         source-root law, gate-enforced)
  cli/
    mod.rs             — the hand-rolled CLI surface: argument grammar,
                         flags, subcommands, validation (no clap; the
                         parser is exact and unit-tested)
  error/
    mod.rs             — the error type: every failure path names itself;
                         exit-code contract (0 ok, 1 runtime, 2 usage)
  util/
    mod.rs             — shared helpers: comm bytes to String (lossless,
                         control-character sanitized), number parsing
  ebpf/
    prebuilt.rs        — the ebpf-prebuilt/ lane's reader: the manifest
                         parser, the ebpf/ tree pin, the parity tests
                         (and the ignored writer test behind
                         scripts/release/refresh-prebuilt.sh)
    mod.rs             — userspace eBPF lane: pin directory contract,
                         kernel floor probe, lane stamp; re-exports
    embedded.rs        — the embedded eBPF object (include_bytes! from
                         OUT_DIR) + the ELF sanity checks; dormant lane
                         compiles an honest refusal instead
    event.rs           — the shared event record (#[repr(C)] twin of the
                         kernel-side struct; #[path]-shared with the
                         ebpf crate so both sides compile the same bytes)
    loader/
      mod.rs           — attach/detach orchestration (load object, attach
                         tracepoint, pin programs + link + maps, chown
                         pins to the invoking user, idempotence, fail
                         protocol)
      reader.rs        — the pinned ringbuf reader: open by pin, drain,
                         loss accounting
  commands/
    mod.rs             — dispatch: argv to command
    run.rs             — the default run: raw event stream to stdout
    doctor.rs          — the diagnostics report: the BUILD block,
                         the kernel/BTF/bpffs/root/tap rows, the eBPF
                         verdict, the warnings (refuses to guess;
                         every verdict names its evidence)
    status.rs          — pin state, counters, loss certificate
    sig.rs             — the sig report (provenance; M0a: honest minimal)
    update.rs          — --check-update (M0a: honest pending stub)
    stubs.rs           — the not-implemented-in-M0a family: non-zero
                         exit, honest message, never a silent no-op
  json/
    mod.rs             — the hand-rolled JSON writer (no serde; exact
                         escaping, tested)
  info/
    mod.rs             — -V version report (name, version, description,
                         architecture: oxyzenQ-77ADC, build, license)
  theme/
    mod.rs             — theme scaffolds: 8 color palettes, 5 frameworks
                         (parse + validate now; TUI render is M0b)
  terminal/
    mod.rs             — custom terminal layer scaffold (termios raw
                         mode + ANSI writer; the M0b TUI's foundation)

ebpf/                  — the pure-Rust eBPF crate (aya-ebpf 0.3; the
                         detached-workspace discipline: the empty
                         [workspace] keeps it outside the root build
                         graph, its own dated nightly pin drives the
                         bpfel cross-build, build.rs nests the build
                         and embeds the object)
  ebpf/src/main.rs     — the M0a probe: the sched:sched_process_exec
                         tracepoint; ringbuf events (tgid, pid,
                         cgroup_id, comm) + the loss counter array
  ebpf/bpfel-unknown-none.json — the repo-local target spec (atomic-cas
                         enabled, the lineage pin)
  ebpf/.cargo/config.toml — the bpfel build flags (build-std, cpu v3,
                         BTF debug info)

test/                  — the integration test tree (unit tests live
  integration/            beside their modules; the one integration
                         main.rs         target exercises the built
                         binary's CLI surface rootless)

scripts/
  build.sh             — check-all orchestration (fmt + clippy + tests
                         + musl release build; the 2-minute local cap
                         is the owner rule, CI owns the heavy lifting)
  gate-keepers.sh      — the wholesale non-code gates (headers, perms,
                         emoji ban, dep bans, lowercase law, src-root
                         law, language discipline; self-installs the
                         pre-commit hook)
  gates/               — the individual gate scripts
  setup.sh             — the lazy one-command pipeline (bootstrap +
                         release tier + self-test + hook wiring)
  lib/
    miri.sh            — the Miri runner (audited families, stamp
                         contract; build.sh miri dispatches it)
    ux_palette.sh      — the shared brand palette (bash twin of the
                         CLI's color tiers)
  bench/
    resource-contract.py — the resource contract engine (cold start,
                         RSS, leak slope, throughput; RRC-VERDICT)
  netrunner/
    critical-sim.sh    — the critical-usage simulation (uid-adaptive:
                         live attach + canary as root, refusal
                         direction as non-root)
  tests/
    lane-expiry-family-test.sh — unit tests of the lane regex family
  ci/
    supplychain-verdict.sh — the RustSec sentinel (pre/post/verdict)
    lane-janitor.sh, lane-expiry.sh, lane-watchdog.sh — the lane
                         hygiene trio
  dev/
    bootstrap-ebpf.sh  — rootless eBPF toolchain bootstrap (dated
                         nightly + bpf-linker 0.11.1)
    install-bpf-linker.sh — the pinned static bpf-linker installer
    version-to.sh      — the version manager (census sibling scan,
                         two-speed lock heal, changelog ledger carry)
    update-deps.sh     — refreshes EVERY committed Cargo.lock
    security-sweep.py  — the AXP1-ZnQ sentinel (pre/post/verdict)
    axp1znq_resolve.py — the apt-mirror failover resolver
  package/
    install-on-my-machine.sh — the owner's one-click install (CPU
                         level detect, parity alias build, /usr/bin,
                         -V verify)
    uninstall.sh       — the uninstall twin (pins swept first)
  supermassive/
    test.py            — the M0a harness: runs what M0a can prove
                         (rootless unit + CLI battery + static gates);
                         the multi-kernel KVM matrix is named pending,
                         never faked
    surfaces/          — alpine-smoke.sh + container-e2e.sh (the
                         docker surfaces the CI lanes drive)

fuzz/                  — the fuzz workspace (separate Cargo.lock on
                         purpose): comm_render, json_escape,
                         cli_parse - each path-includes the src/
                         bytes the binary ships; seeds/ are the
                         committed anchors, the grown corpus stays
                         untracked
repos-for-ci/          — the tested apt mirror pool (AXP1-ZnQ)

docs/                  — the documentation tree (RULES, ARCHITECTURE,
                         USAGE, KERNEL_COMPATIBILITY, SAFETY_ANALYSIS,
                         VERIFY_RELEASE, CLAIMS_VERIFICATION, ...)
assets/gpg/            — the maintainer's public signing key + pinned
                         fingerprint (no secrets, ever)
IP-EVIDENCE/           — provenance manifests (hashes only of files
                         that exist; the master logo is pending owner
                         supply and is NOT fabricated)
.github/workflows/     — ci, gate-keepers, codeql, reproducible,
                         release (scaffolded, never auto-tagging),
                         crates-io (scaffolded, publish blocked),
                         audit, docs-ci, fuzz, miri, lane-janitor,
                         maintenance (the Dragon Guard), netrunner,
                         resource-contract, supermassive-alpine,
                         supermassive-container, cla-dco,
                         supermassive
```

## Coding Standards

1. **LOC limit**: < 600 lines per `.rs` file (hard cap, owner rule —
   the `// LOC_EXEMPT:` marker is retired for Rust, an over-cap file is
   split into modules; enforced by `scripts/gates/check-loc.sh`, wired
   into `gate-keepers.sh` — the rule's home is
   [docs/RULES.md](docs/RULES.md#file-size))
2. **Copyright + SPDX**: every source, config, and doc file must carry,
   within its first 10 lines:

   ```
   SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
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
   (never `stable` — dormant-mode policy). Bump with
   `./scripts/dev/rust-version-to.sh <X.Y.Z>`; sync enforced by
   `scripts/gates/check-rust-version-sync.sh`.
5. **No tc/nft/systemd-wrapper**: pure eBPF only on `main`
6. **Fail-safe**: BPF programs return 1 (allow) on every error path
7. **Lowercase units**: rate formats use `kb`, `mb`, `gb` (no uppercase, no `/s`)
8. **Dependency discipline** (NIGHT-hunt-6 supply-chain rule): every
   direct dependency needs live call sites and an entry in
   `docs/DEPENDENCY_AUDIT.md`; feature lists are trimmed to the modules
   actually used (`default-features = false` + explicit features, see
   the `clap`/`nix` entries in `Cargo.toml`); zero-call-site deps get
   removed, not kept "for later". No time crates — wall-clock math is
   the Hinnant civil-from-days algorithm in `build.rs` (chrono is
   banned in `deny.toml`; re-adding it fails CI). `deny.toml` runs the
   full feature graph (`all-features = true`), so the eBPF subtree is
   inside every advisories/licenses/bans check.
9. **English-only language**: comments, docs, script text, and string
   literals are pure English (chat may be mixed-language; committed
   artifacts never are). Non-Latin scripts appear only as
   marker-declared Unicode fixtures (`// NON_LATIN_FIXTURE:`).
   Enforced by `scripts/gates/check-language.sh` (gate-keepers section 14;
   the CI `gatekeepers` job runs the whole script wholesale).

## Pre-commit

```bash
./scripts/build.sh check-all
./scripts/gate-keepers.sh
```

`build.sh check-all` runs the Rust-side gates: toolchain check, cargo fmt
--check, cargo clippy --all-targets --all-features -D warnings, cargo test,
cargo audit + cargo deny (both skip with a warning when not installed),
the repository policy check (check-policy.py), and the version-string
anti-pattern check. The `-q` / `--quiet` option cuts the output down to
the essentials — per-check OK lines, warnings, failures, no banners — and is
the exact shape the CI "build.sh check-all -q" job runs (NIGHT-boost-7;
renamed from "Lint & Test" in NIGHT-boost-11): the gate
CI enforces and the gate the owner runs before a commit are one
invocation, so the two can never drift apart. One environment note for
shallow clones (`--depth=1`): cargo-deny reads `.git/FETCH_HEAD` for the
commit timestamp, and the clone only writes it on its first fetch —
run `git fetch` once before the first deny check. `check-all` now names
that fix up front instead of letting the cryptic
"failed to get 'FETCH_HEAD' metadata" error surface (the
night-verdict-closure-T8 find).

Tests are hermetic by contract (the night-peak-lts closure review's
CLAR-2): every color/term environment variable a test depends on is
pinned by the test itself — `env -i HOME=$HOME PATH=$PATH cargo
test` must pass, and the CI's does. If a test fails under your
shell's `NO_COLOR`/`CLICOLOR*`/`TERM` but passes under `env -i`,
that is the test's bug, not your environment's — fix the pin, never
the shell.

`gate-keepers.sh` runs the numbered non-code gate sections (the script
header is the living inventory): SPDX license headers (check-headers.sh),
file permission guard (644 files / 755 executables and directories), the
repo-wide emoji sweep, the dependency bans (check-dep-bans.sh), file
naming case (check-name-case.py), the src-root law (check-src-root.sh),
the 600-line Rust LOC cap (check-loc.sh), the script LOC caps with the
LOC_EXEMPT marker mechanism (check-scripts-loc.sh), the toolchain-pin
sync check (check-rust-version-sync.sh - both pin families, the stable
toolchain and the eBPF nightly, NIGHT-lts-9), signature assets
(check-signature-assets.sh), version parity across every own-version
sibling manifest and lock (check-version-parity.sh), README/license
price parity (check-readme-prices.sh), the actions-pin health advisory
(check-actions-pins.sh), and the fuzz include law (check-fuzz-includes.sh),
plus the syntax sub-checks (bash -n over shell scripts, TOML and YAML
parse validation), rustfmt on the ebpf/ crate (the exact
CI-parity command the Gate-keepers workflow runs — the former
clang-format gate retired with the C sources in NIGHT-improve-1
phase 3), the documentation disclaimer
check (inject-disclaimer.sh), the test-tree discipline (NIGHT-hunt-17:
every .rs test file under the single `test/` tree), the English-only
language gate (check-language.sh), the python lint + format gate
(ruff, NIGHT-improve-13 cosmostrix parity: ruff check with the explicit
.ruff.toml rule set + ruff format --check at the scripts/ house width,
line 100), the 1000-line scripts LOC cap (check-scripts-loc.sh,
NIGHT-lts-2), and the release -C parity gate
(check-release-parity.sh, NIGHT-lts-9: the local pro-linux-amd64-*
aliases match the release matrix's codegen tokens), and the prebuilt
eBPF parity gate (check-prebuilt-parity.sh, NIGHT-ask-2: the lane's
structural rows — the manifest parses, every object is an ELF of the
size its manifest row pins; the BLAKE3 rows, object and ebpf/ tree,
are held by the parity tests in src/ebpf/prebuilt.rs that ride every
cargo test, so any ebpf/ change fails CI until
refresh-prebuilt.sh regenerates the lane). And the README price-echo
gate (check-readme-prices.sh, night-master-hardening-1): the
COMMERCIAL_LICENSE.md tier matrix is the one home for every price
figure — the README carries the story and the pointer, never the
numbers, and a re-echoed figure reds the push. The script's first run on
a clone also self-installs .githooks/pre-commit (NIGHT-dinner-1:
git config core.hooksPath=.githooks, repo-local) — from then on
every commit executes scripts/gates/check-commit-gate.sh (the
commit-law arm) and the advisory CI actions-pin health arm
(NIGHT-improve-40: check-actions-pins.sh reads every `uses:` pin's
freshness against upstream at commit time, classifies what it finds
MAJOR/MINOR/PATCH, and prints the verdict — current costs one line
(zero in auto mode), behind prints the table with its heal
commands; the verdict is
cached in .git/zyclanium/ keyed on the workflows' content, so a
fresh commit costs nothing. Advisory by default because pin
freshness is a remote fact — a laptop without network, quota, or
the tools skips with a note instead of pretending; strict is an
opt-in: git config zyclanium.actionsHealthCheck strict blocks on a
known-stale verdict; auto re-verifies cold, heals via the sweep's
--apply, stages the healed pins, and asks for exactly one
re-commit (the re-commit reads current and is silent);
ZYCLANIUM_ACTIONS_HEALTH=off silences it, and
--no-verify skips every hook as git itself promises). Missing tools
are skipped with a warning locally; the
Gate-keepers workflow (.github/workflows/gate-keepers.yml, unfiltered —
every push, docs-only included) runs the entire script wholesale with
every tool installed, so each section — current and future — is
enforced on every push. The build workflows carry the complementary
contract (NIGHT-boost-9, cosmostrix filter lineage): ci.yml's
`paths:` filter covers the surfaces its jobs compile or execute —
the Rust trees, the cargo manifests, deny.toml, and the whole
`scripts/**` tree as ONE directory glob (never a list of hardcoded
filenames: every new script a CI step consumes is covered without a
filter edit, and a missed edit would mean a silently skipped run);
every other change (docs, lint configs) rides the Gate-keepers
workflow alone and skips the compilers it cannot affect.

The third contract is the Supermassive workflow
(.github/workflows/supermassive.yml, NIGHT-ultimate-3's re-issued
label consolidated in NIGHT-improve-31; see the retired e2e.yml /
e2e-kernel-floor.yml headers in git history for the two-workflow
era): where the other workflows prove the CI-shaped surfaces with
CI-shaped steps, supermassive.yml proves the OWNER-FACING path —
it runs `scripts/setup.sh` itself (rustup resolving the toolchain
pin, bootstrap installing the dated nightly + bpf-linker into
$HOME, then the static musl flagship build — the only libc shape,
night-dragon-maintenance-6) and then BOTH supermassive
batteries inside a KVM micro-VM, under two resource envelopes
DERIVED from the runner at boot time (NIGHT-improve-33, the owner's
"cpu core, ram, etc don't set fixed let dynamic"; the small
envelope is renamed low — NIGHT-blade-3) — low specs (a quarter of
the cores floored at 1 + an eighth of the RAM floored at 1024 MB,
booting the TRUE documented floor kernel: Alpine's linux-lts 6.6
LTS line, fetched live from the v3.20 branch (no frozen mirror)) and
best specs (every core +
three quarters of the RAM, booting the archive's LATEST kernel,
resolved dynamically at run time — the dists index, each Release's
Date+Codename, the two newest distinct codenames, and the newest
generic unsigned image across their main + -updates pockets wins
via sort -V) — so the kernel span (the 6.6 floor to latest head) and
the machine span are proven per push. The payload is the static
musl flagship on the frozen ubuntu:22.04 userland (NIGHT-blade-12
once crossed the envelopes with the payload's libc, {low, best} x
{gnu, musl}; night-dragon-maintenance-6 retired the gnu legs with
the gnu packaging — the era's same-distro 24.04-rootfs runs and
their full-battery verdicts stand in the history). Since
night-dragon-maintenance-2 the lane rides every push UNFILTERED —
the former estate-wide glob spelling's sync tax outgrew the
runner minutes it saved, so any change to anything burns every
leg (the night-hunt-34 rule's whole-tree shape); `workflow_dispatch`
fires all four legs on demand — the pre-release machine-qualification
run. Since night-frontier-Z27 the lane also carries the rootless
`sensitivity-census` job: the harness-sensitivity census seeds
real faults into the law files and the committed proof records
and requires every instrument to catch its own (D27 — the one
green verdict that means the other instruments can be red),
riding the ci.yml musl lane's own toolchain recipe with the
musl cache restored via restore-keys.

The fourth contract is the release pipeline itself
(.github/workflows/release.yml, hardened in NIGHT-lts-9): a tag
push builds the four arch-baseline packages under invariants the
workflow enforces by itself, fail-closed. The version contract
holds at TWO levels — Cargo.toml's package version must equal the
tag BEFORE any compile cost is spent (the pre-build check), and
the built artifact must name the tag's version in its own self
report AFTER the build (the v3 legs execute `-V` and grep the
`zyclanium: vX.Y.Z` header; the AVX-512 v4 legs, which a runner may
be unable to execute, grep the embedded version literal in the
bytes). The toolchain contract covers BOTH pin families: the
stable toolchain via RUST_VERSION (checked by
check-rust-version-sync.sh) and the dated eBPF nightly across
every site it lives in — the workflow installs, build.rs's
EBPF_TOOLCHAIN const, scripts/dev/bootstrap-ebpf.sh,
scripts/package/uninstall.sh, and
ebpf/rust-toolchain.toml as the authority (a half-bumped pin means
CI installs one nightly while build.rs invokes another). The
signing contract confines the GPG passphrase to the two steps that
use it — it never enters GITHUB_ENV, so no later step (including
the third-party upload-artifact action) ever sees it; only the
public key id crosses steps. And the parity contract
(check-release-parity.sh, gate 17) keeps the local
`cargo pro-linux-amd64-*` aliases' -C codegen tokens equal to the
release matrix's rustflags, so the README's "a local build
reproduces the release artifact's optimization tier" is enforced,
not asserted.

## Branch Strategy

The branch table lives once in the
[README](README.md#branches) — `main`, pure eBPF v11.x, maintenance
mode (branch history and the retired `intergalaxion` note are in
[docs/COSMIC_DRAGON_ARCHITECTURE.md](docs/COSMIC_DRAGON_ARCHITECTURE.md)).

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
