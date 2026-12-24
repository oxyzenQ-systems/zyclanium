#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only — zyclanium is a Linux resource monitor; no other
# OS is supported (the recipe is git + cargo + coreutils).
#
# update-deps.sh (night-zen-1) — refresh EVERY Cargo.lock in the repo,
# not just the root one. The weekly lane (Dragon Guard - Dependency
# Maintenance) used to run a bare `cargo update` at the root, which
# only touches the root lock: fuzz/, ebpf/, and scripts/audit/harness/
# each carry their own lock and silently drifted. This script
# auto-detects every tracked manifest (git ls-files, so generated and
# target/ manifests are excluded by construction) and runs
# `cargo update` in each workspace directory.
#
# The eBPF note (M0a): zyclanium carries no ebpf-prebuilt/ lane yet
# (the named gap - the package lane builds the object from source and
# proves its byte-identity instead), so an ebpf/ lock refresh needs
# no pin refresh; the note stays here so the port of that lane gives
# this script its rider back (the zylaxion shape - the ONE WRITER,
# never a second implementation of the recipe). The nightly pin +
# bpf-linker prerequisites for any ebpf build come from
# scripts/dev/bootstrap-ebpf.sh.
#
# Usage: scripts/dev/update-deps.sh
# Exit codes: 0 all locks refreshed; 1 a cargo update failed.

set -euo pipefail
cd "$(dirname "$0")/../.." # repo root

# The toolchains live outside the default PATH in some invocation
# contexts (cron runs non-login shells): the bootstrap installs cargo
# tools into ~/.cargo/bin and bpf-linker into ~/.local/bin — the same
# contract regenerate-ebpf-prebuilt.sh applies to its own invocations.
for bin_dir in "${HOME}/.cargo/bin" "${HOME}/.local/bin"; do
        [ -d "${bin_dir}" ] && PATH="${bin_dir}:${PATH}"
done
export PATH

# Every tracked manifest is its own lock surface (the root workspace,
# fuzz/, ebpf/, proofs/, scripts/audit/harness/). git ls-files is the
# source of truth: only manifests the repo actually tracks get
# refreshed, and build outputs never leak into the list. The list
# stays null-delimited end to end (night-zen-2): a future manifest
# under a directory whose name carries whitespace survives the
# iteration intact — a newline-joined list would split the path and
# run cargo update against the wrong directory.
manifest_count=0
while IFS= read -r -d '' manifest; do
        manifest_count=$((manifest_count + 1))
        dir=$(dirname "$manifest")
        echo "update-deps: cargo update in ${dir}"
        (cd "$dir" && cargo update)
done < <(git ls-files -z -- '*Cargo.toml' | LC_ALL=C sort -z)

if [ "${manifest_count}" -eq 0 ]; then
        echo "update-deps: no tracked Cargo.toml found" >&2
        exit 1
fi

# M0a: no prebuilt pin to refresh (the named gap above) - the ebpf/
# sibling lock rides the same commit as the rest, and the package
# lane's two-route byte-identity proof guards the object at ship
# time.
echo "update-deps: all locks refreshed (every committed workspace)"
