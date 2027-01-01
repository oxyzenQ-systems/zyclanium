#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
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
#   ./scripts/release/refresh-prebuilt.sh           # the one writer
#   ./scripts/release/refresh-prebuilt.sh --check   # read-only verdict
#
# --check answers one question and writes nothing: is the tracked
# lane in parity with the ebpf/ tree and the source build? It runs the
# same parity tests the writer ends with; the weekly maintenance lane
# rides it first and calls the writer only when the pin lags (the
# reference shape: the one writer heals where the full toolchain is
# already installed). By hand the writer is the habit - the verdict
# costs a build too.
#
# Exit codes: 0 the lane is regenerated (or, under --check, verified)
# and in parity; 1 a build or parity step failed, or the checked lane
# is stale; 2 usage error.

set -euo pipefail

CHECK_ONLY=0
case "${1:-}" in
	"") ;;
	--check) CHECK_ONLY=1 ;;
	-h | --help)
		sed -n '6,/^set -euo/p' "$0" | sed '$d' | sed 's/^# \{0,1\}//'
		exit 0
		;;
	*)
		echo "usage: $0 [--check] (unknown argument: $1)" >&2
		exit 2
		;;
esac
if [ "$#" -gt 1 ]; then
	echo "usage: $0 [--check] (one argument at most)" >&2
	exit 2
fi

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

if [ "${CHECK_ONLY}" -eq 1 ]; then
	say "checking the lane (the parity tests, read-only)"
	if cargo test --locked --all-features ebpf::prebuilt; then
		say "in parity: the tracked lane matches the ebpf/ tree and the source build"
		exit 0
	fi
	say "STALE: the tracked lane does not match the ebpf/ tree or the source build - run the writer" >&2
	exit 1
fi

say "writing ebpf-prebuilt/ (the ignored writer test)"
cargo test --locked --all-features write_the_lane -- --ignored --nocapture >/dev/null

say "verifying the lane (the parity tests)"
cargo test --locked --all-features ebpf::prebuilt

say "done: ebpf-prebuilt/ is regenerated - commit it with the ebpf/ change"
