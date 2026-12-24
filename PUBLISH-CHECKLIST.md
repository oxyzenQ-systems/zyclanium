<!--
  SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
  SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
-->

# zyclanium publish checklist

The first landing is the owner's hand, always — the agent does NOT
publish; crates.io is the owner's manual step. This checklist is
the publish lane for the day the owner flips `publish = false` in
Cargo.toml and cuts the landing.

## What the tree must prove before the flip

- `publish = true` in Cargo.toml (the one-line flip), and the
  version mirrors across the tree via
  `./scripts/dev/version-to.sh v<VERSION>` (root manifest + lock
  + `ebpf/` sibling + the CHANGELOG ledger + README surfaces, in
  one command).
- Every gate on the tree's battery is green:
  `./scripts/build.sh check-all` + `./scripts/gate-keepers.sh`.
- The registry lane's build recipe compiles with eBPF enabled and
  no toolchain on the target: today that means the crates-io lane
  bootstraps the dated nightly + bpf-linker and builds the object
  from source (the prebuilt-object lane is NOT ported yet — a
  named gap, never papered over). If the registry build must not
  need the nightly, port `scripts/dev/regenerate-ebpf-prebuilt.sh`
  + `ebpf-prebuilt/` FIRST, then flip.
- `cargo publish --dry-run --locked` passes on the tagged tree,
  and the packaged size stays inside the gate's cap
  (`scripts/gates/check-package-size.sh` when ported; until then
  `cargo package --list` reviewed by eye, size printed).
- The release lane (release.yml) has produced a signed-or-
  checksummed `linux-amd64-v3-musl` tarball whose manifest the
  verifier reads (`docs/VERIFY_RELEASE.md` steps, executed once
  by hand).
- CI green on the exact commit the tag points at: ci,
  gate-keepers, codeql, audit, docs-ci, fuzz, miri, resource-
  contract, netrunner, supermassive, supermassive-alpine,
  supermassive-container, reproducible — every lane, no red left.

## The owner runs these commands (in order, on the personal laptop)

1. `cargo login` (paste the crates.io API token; the token is
   personal, never committed, never shared).
2. `cd /path/to/zyclanium && git pull`
3. Tag the release (the release lane triggers on `v*` tags):
   `git tag -a v<VERSION> -m "v<VERSION>"` then
   `git push origin v<VERSION>` — CI builds the musl shape and
   publishes the GitHub release.
4. `cargo publish --locked`
   (do NOT pass --allow-dirty here; the tree must be clean.)
5. Verify: `curl -s https://crates.io/api/v1/crates/zyclanium`
   returns 200.
6. In a fresh directory: `cargo install zyclanium --locked` and
   run `zyclanium doctor`. The kernel/BTF/bpffs rows must name
   their evidence, and `zyclanium -V` must report the version and
   the `eBPF lane` line the build actually carried.

## What this checklist does NOT do

- It does NOT publish from any agent or CI lane — the registry
  upload is the owner's manual step, by design.
- It does NOT promise the prebuilt-eBPF registry lane: until that
  lane exists, the registry build bootstraps the toolchain from
  source, and the checklist says so above instead of pretending.
- It does NOT reopen pricing: the ladder lives in
  [COMMERCIAL_LICENSE.md](COMMERCIAL_LICENSE.md) and is aligned
  with zejtron; pricing rides independently of the release
  cadence.
