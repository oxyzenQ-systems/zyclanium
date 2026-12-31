#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# The build/check orchestrator.
#
#   ./scripts/build.sh check-all      fmt --check, clippy (both lanes),
#                                     tests (both lanes), musl release
#                                     build (the CLI battery is the
#                                     supermassive harness's, not here)
#   ./scripts/build.sh check-all -q   essentials only (the CI shape)
#   ./scripts/build.sh build          debug build (full lane)
#   ./scripts/build.sh test           both test lanes
#   ./scripts/build.sh package        the release package lane (the
#                                     one-writer recipe: build +
#                                     verify + proof + checksums -
#                                     scripts/release/package-release.sh)
#   ./scripts/build.sh clean          cargo clean + the ebpf tree
#   ./scripts/build.sh fmt            rustfmt write
#   ./scripts/build.sh miri [--filter P] [--no-install] [--full]
#                                     Miri UB verification of the
#                                     pure-Rust families (the audited
#                                     list + stamp contract live in
#                                     scripts/lib/miri.sh)
#
# Owner rule: check-all carries a STRICT 2-MINUTE local cap - the
# timeout guard kills a runaway run; CI owns the heavy lifting. The
# package lane carries its own budget (a release build + the
# two-route byte-identity proof) and is not capped by that rule.

set -uo pipefail
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

QUIET=0
COMMAND="${1:-check-all}"
[ "${2:-}" = "-q" ] || [ "${2:-}" = "--quiet" ] && QUIET=1

say() { [ "$QUIET" -eq 1 ] || echo "[build.sh] $*"; }
die() { echo "[build.sh] ERROR: $*" >&2; exit 1; }

# The 2-minute cap (owner rule): everything below runs inside it
# or gets killed. The musl release build is the longest pole.
CAP_SECONDS=120
cap_run() {
	local label="$1"; shift
	if command -v timeout >/dev/null 2>&1; then
		timeout --foreground "$CAP_SECONDS" "$@" || die "$label exceeded the ${CAP_SECONDS}s cap or failed"
	else
		"$@" || die "$label failed (no timeout binary for the cap)"
	fi
}

check_tool() { command -v "$1" >/dev/null 2>&1 || die "missing tool: $1"; }

case "$COMMAND" in
check-all | --check-all)
	check_tool cargo
	check_tool rustup
	say "fmt --check"
	cargo fmt --check || die "rustfmt: run ./scripts/build.sh fmt"
	say "clippy: full lane"
	cap_run clippy-full cargo clippy --all-targets --all-features --locked -- -D warnings
	say "clippy: dormant lane"
	cap_run clippy-dormant cargo clippy --all-targets --no-default-features --locked -- -D warnings
	say "tests: full lane"
	cap_run tests-full cargo test --all-targets --all-features --locked
	say "tests: dormant lane"
	cap_run tests-dormant cargo test --all-targets --no-default-features --locked
	say "musl release build (the release lane)"
	if rustup target list --installed 2>/dev/null | grep -q x86_64-unknown-linux-musl; then
		cap_run musl cargo build --release --locked --target x86_64-unknown-linux-musl
	else
		say "SKIP: musl target not installed (rustup target add x86_64-unknown-linux-musl)"
	fi
	say "check-all: green"
	;;
build)
	check_tool cargo
	cargo build --locked || die "debug build failed"
	;;
test)
	check_tool cargo
	say "tests: full lane"
	cargo test --all-targets --all-features --locked || die "full-lane tests failed"
	say "tests: dormant lane"
	cargo test --all-targets --no-default-features --locked || die "dormant-lane tests failed"
	;;
package)
	# The one-writer recipe: build + verify + proof + checksums.
	# Not capped by the 2-minute rule (a release build is the
	# point of the lane).
	bash scripts/release/package-release.sh || die "the package lane failed"
	;;
miri)
	# Miri UB verification of the pure-Rust families (the audited
	# list lives in scripts/lib/miri.sh). Not capped by the
	# 2-minute rule: an interpreted run is the point of the lane.
	# The dispatch is zylaxion's shape: build.sh parses the miri
	# args, SOURCES the lib, and calls run_miri (one implementation,
	# two surfaces - CI runs the same function).
	shift || true
	while [ "$#" -gt 0 ]; do
		case "$1" in
		--filter)
			[ "$#" -lt 2 ] && die "--filter needs a pattern argument"
			MIRI_FILTER="$2"
			shift 2
			;;
		--no-install)
			MIRI_NO_INSTALL=1
			shift
			;;
		--full)
			MIRI_FULL=1
			shift
			;;
		*)
			die "usage: ./scripts/build.sh miri [--filter <pat>|--no-install|--full]"
			;;
		esac
	done
	# shellcheck source=lib/miri.sh
	. "${REPO_ROOT}/scripts/lib/miri.sh"
	run_miri
	exit 0
	;;
miri-status)
	. "$(pwd)/scripts/lib/miri.sh"
	show_miri_status
	;;
clean)
	check_tool cargo
	cargo clean || die "cargo clean failed"
	rm -rf ebpf/target || die "the ebpf target tree would not go"
	say "clean"
	;;
fmt)
	check_tool cargo
	cargo fmt || die "rustfmt failed"
	;;
*)
	die "unknown command: $COMMAND (try check-all | build | fmt)"
	;;
esac
