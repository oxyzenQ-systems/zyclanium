<!--
  SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
  SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
-->

# maintenance playbook (owner)

How zyclanium is kept: the lanes, the rituals with hard rules, and
the wake-up checklist for picking the repo back up after time away.
The tell-once law applies - each section points at the doc or
script that owns the full story instead of repeating it.

## 1. the two build lanes

zyclanium builds two ways, and both must stay green:

- **The full lane** (`cargo build` - the default): the eBPF feature
  compiles the kernel object through the nested `ebpf/` workspace
  and embeds it. Needs the dated nightly pin, the stable 1.101.0
  toolchain, and bpf-linker 0.11.1 on PATH
  (`scripts/dev/install-bpf-linker.sh`).
- **The dormant lane** (`cargo build --no-default-features`): the
  honest-refusal build for hosts without the eBPF toolchain - no
  aya, no object, and every surface that needs the oQs-ZADC names its
  absence (`HALF-LIFE`, `eBPF: NOT SUPPORTED`) instead of
  pretending. CI runs both lanes on every push; a dormant-only
  regression still fails the build.

The registry lane (a tarball carries no `ebpf/` tree) stages the
maintainer-built object tracked in `ebpf-prebuilt/` instead of
compiling; the release lane compiles from source like any checkout,
and the parity tests hold the two to the same bytes (the lane facts
live in [ARCHITECTURE.md](ARCHITECTURE.md); the freshness contract
in section 4 below).

## 2. the gates and the two-minute cap

`scripts/gate-keepers.sh` is the commit-time truth - thirty-four
sections, the full map in that script's own header: the license
headers and permissions, the emoji, language and tracked-name sweeps
(each proven by its planted `--self-test`), the CI runtime caps,
dep bans, the lowercase and source-root laws, the LOC caps, the
toolchain pin sync, the signature assets, README prices, actions
pins, the prebuilt parity rows, the branding law, doc links, the
scale claims, the harness references, the two commit gates (shape and
trailers), the evidence manifest, the syntax parses, and the linter
seats (yamllint, actionlint, codespell, markdownlint, ruff).
`scripts/build.sh check-all -q` runs fmt + clippy (both lanes) +
tests under a STRICT two-minute local cap - if it exceeds two
minutes, kill it and let CI carry the heavy lifting; that cap is
the owner's rule, not a suggestion. CI re-runs everything anyway.
On every push (and most lanes on a pull request): the CI lane
(`ci.yml`), gate-keepers, docs (`docs-ci.yml`), miri, fuzz, the
proofs lane (proptest exhaustion of the pure cores' laws, 4096
cases per law, rootless), audit (cargo-deny advisories),
reproducible, the resource contract, netrunner, the supermassive
family (`supermassive.yml` rootless, the alpine smoke, the
container E2E) and the kernel-witnesses matrix; the CLA/DCO gate on
pull requests. On a `v*` tag: the crates-io dry run and the release
lane. On schedules: the weekly Supply-Chain Sentinel
(`maintenance.yml` - the committed locks refreshed and shipped as a
reviewable PR, never pushed straight to main) and the daily Lane
Janitor (`lane-janitor.yml`).

## 3. the evidence manifest ritual

The manifest (`IP-EVIDENCE/manifests/SHA256SUMS`) must travel with
the tree it describes. The ritual with a hard rule: after any tree
change, run `scripts/dev/generate-evidence-manifests.sh`, verify
`sha256sum -c IP-EVIDENCE/manifests/SHA256SUMS` answers N/N OK with
zero FAILED, and commit the manifest together with the tree. The
guard (`scripts/gates/check-evidence-manifest.sh`, a gate-keepers
section its CI lane runs wholesale) regenerates and diffs it on
every push -
a stale manifest or a drifted file fails the lane by name, with the
heal spelled out in the failure itself.

## 4. the prebuilt eBPF lane (the one ritual with a hash rule)

Any change under `ebpf/` stales the `ebpf-prebuilt/` pin: the
parity tests that ride every `cargo test` fail until
`scripts/release/refresh-prebuilt.sh` regenerates the object and
its manifest (toolchain pin, bpf-linker pin, the ebpf/ tree BLAKE3,
the object's BLAKE3 and size), and the refreshed lane is committed
together with the ebpf/ change. Never hand-edit the manifest; the
writer test is the only pen.

## 5. toolchain and dependency upkeep

- The stable pin is 1.101.0 (`rust-toolchain.toml`) - the minimum
  and the default in one pin - with the MSRV in Cargo.toml
  (`rust-version = "1.101.0"`); bump both together and run
  `./scripts/build.sh check-all` first; the version-sync gate holds
  the pair (it reads `rust-version` against the stable pin and
  fails a floor that is not the default by name; its `--self-test`
  walks that verdict matrix on every gate-keepers run). The proof
  the floor is real: an older rustc refuses
  the build by name (`cargo +<older> check` names the required
  version) - the minimum is what every CI lane builds with.
- The ebpf lane rides the dated nightly
  (`ebpf/rust-toolchain.toml`) and bpf-linker 0.11.1 - three pins
  that move together (the build.rs comment names them). The
  installer verifies the tarball against a pinned SHA-256 before it
  extracts anything (`scripts/dev/install-bpf-linker.sh`), so a
  moved upstream pin is a deliberate edit of that file.
- `./scripts/dev/update-deps.sh` refreshes every tracked Cargo.lock
  (the root, `fuzz/`, `ebpf/`, `proofs/`). An `ebpf/` lock bump
  stales the prebuilt pin, so the weekly lane carries the parity
  rider right after: `scripts/release/refresh-prebuilt.sh --check`
  (the read-only verdict), then the one writer when the pin lags,
  and the healed `ebpf-prebuilt/` stages with the locks (the
  reference lane's shape). By hand the same law: an `ebpf/` lock
  bump lands in one commit with its refresh. The RustSec sentinel
  (`./scripts/ci/supplychain-verdict.sh`) judges every lockfile.
- Dependency changes answer to
  [DEPENDENCY_AUDIT.md](DEPENDENCY_AUDIT.md): a new direct
  dependency needs a live call-site justification in the table, a
  trimmed feature list, and it must not be from the banned family -
  if a task needs serde or clap, the task is wrong.
- Version bumps and tags are the owner's, never the agent's. The
  README price-echo gate holds the tier figures in sync with
  COMMERCIAL_LICENSE.md.

## 6. docs hygiene

The registry is [README.md](README.md) - every doc lands in the
index the same commit it lands in the tree. The branding gate
(`scripts/gates/check-branding-law.sh`) pins BRANDING.md's palette
rows against the code constants; the claims table
(CLAIMS_VERIFICATION.md) is updated the same commit a claim changes;
codespell runs over every tracked doc in CI. A doc that names a
command output or a file path must match the source of truth - the
source is the truth, the doc follows it or fails a gate.

## 7. wake-up checklist (picking the repo back up)

After time away, in order:

1. `git log --oneline -15` and the [CHANGELOG.md](../CHANGELOG.md)
   `[Unreleased]` section - what landed last, what was in flight.
2. `bash scripts/gate-keepers.sh` and
   `timeout 120 bash scripts/build.sh check-all -q` - the tree must
   be green before anything new starts (kill at two minutes; CI
   carries the heavy lifting).
3. `sha256sum -c IP-EVIDENCE/manifests/SHA256SUMS | grep -cv ": OK$"`
   - zero is the only healthy answer; anything else means the tree
   and the manifest drifted (run the generator, commit it).
4. `cargo test --all-features --locked` and
   `cargo test --no-default-features --locked` - both lanes green,
   including the ebpf-prebuilt parity tests (a stale pin names
   itself: refresh-prebuilt.sh, section 4).
5. Check the CI lanes on the last pushed commit
   (`https://github.com/oxyzenQ-systems/zyclanium/actions`) - a
   red lane from before the break is the first task back.
6. Re-read the status ledger in CLAIMS_VERIFICATION.md and the
   unresolved owner decisions. Those constraints are the roadmap;
   permanent refusals remain product boundaries.

## 8. what maintenance is NOT

No version bumps, no tags, no dependency upgrades "while we're in
there", no refactors a task did not ask for, no new surfaces
beyond a task's charter (the TUI render lane, the focused views'
refusals and the update-check lane are all live now). The LTS
focus: if a thing is already at peak, skip it and move on.
