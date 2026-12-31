#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# ZYCLANIUM PREBUILT eBPF OBJECT REFRESH (NIGHT-ask-2)
#
# Regenerates ebpf-prebuilt/ - the maintainer-built eBPF object and its
# provenance manifest that a registry tarball ships (cargo's package
# walk skips the detached ebpf/ workspace, so a tarball carries this
# object instead) and that an opt-in build stages through
# ZYCLANIUM_USE_PREBUILT_EBPF=1. The release lane builds from source;
# the parity tests pin the tracked object to that source build, so the
# two lanes embed identical bytes.
#
# This script is the ONE WRITER of the lane. The recipe reuses the
# repo's own validated build: `cargo build --locked` at the root drives
# build.rs's full pipeline (the prerequisite preflight, the nested
# nightly cross-compile, the structural validation), and the ignored
# writer test in src/ebpf/prebuilt.rs then copies the object the build
# just staged and records its provenance. Writer and reader share that
# file's hash recipe (the crate's own std-only BLAKE3 - no external
# digest tool), and the script ends by running the parity tests, so a
# lane that cannot pass its own gate is never left behind.
#
# When to run: after ANY change under ebpf/ (sources, Cargo.toml,
# Cargo.lock, rust-toolchain.toml, .cargo/config.toml, the target
# spec). The parity tests fail every `cargo test` until the refresh
# lands, so the normal flow is "edit ebpf/, run this script, commit
# ebpf-prebuilt/ with the change".
#
# Usage (from the repo root, with the eBPF toolchain bootstrapped):
#   ./scripts/release/refresh-prebuilt.sh
#
# Exit codes: 0 the lane is regenerated and in parity; 1 a build or
# parity step failed.

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_ROOT"

# The install locations are not on PATH in every invocation context
# (non-login shells): the bootstrap installs bpf-linker into
# ~/.local/bin, so prepend it before the build script's preflight.
[ -d "${HOME}/.local/bin" ] && PATH="${HOME}/.local/bin:${PATH}"
export PATH

say() { echo "[refresh-prebuilt] $*"; }

say "building the eBPF object from source (the validated pipeline)"
cargo build --locked

say "writing ebpf-prebuilt/ (the ignored writer test)"
cargo test --locked --all-features write_the_lane -- --ignored --nocapture >/dev/null

say "verifying the lane (the parity tests)"
cargo test --locked --all-features ebpf::prebuilt

say "done: ebpf-prebuilt/ is regenerated - commit it with the ebpf/ change"
