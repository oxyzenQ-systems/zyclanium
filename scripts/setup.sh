#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# scripts/setup.sh - the lazy one-command pipeline (the zyntralium
# template, zyclanium edition, night-masterzen-1).
#
# For the owner who does not want to remember the order: this runs
# the WHOLE bring-up - the eBPF toolchain bootstrap, the release-tier
# musl build, the rootless self-test, and the git-hook wiring - then
# hands back a menu of next steps. Every phase is idempotent:
# re-running skips satisfied work (the bootstrap re-checks in
# seconds, cargo rebuilds incrementally, the harness just runs).
#
# The pipeline (each phase must pass before the next starts):
#   1. bootstrap-ebpf.sh   - the dated nightly pin + bpf-linker 0.11.1
#   2. the release tier    - cargo pro-linux-amd64-v3-musl (the parity
#                            alias; never a bare cargo build)
#   3. rootless self-test  - scripts/supermassive/test.py (the M0a
#                            harness; attach lanes need root and are
#                            reported, not faked)
#   4. hook wiring         - core.hooksPath=.githooks (the gates)
#
# Usage:
#   ./scripts/setup.sh              # everything
#   ./scripts/setup.sh --skip-heavy # bootstrap + build + hooks only
#
# Run as your NORMAL user (not root): phases 1-2 install into $HOME.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
cd "${REPO_ROOT}"

# The tiers come from the shared brand palette - the bash twin of the
# CLI's color tiers (mono when piped).
# shellcheck source=scripts/lib/ux_palette.sh
. "${SCRIPT_DIR}/lib/ux_palette.sh"

ok() { echo -e "${GREEN}[setup]${NC} $1"; }
warn() { echo -e "${YELLOW}[setup]${NC} $1"; }
die() {
	echo -e "${RED}[setup]${NC} $1" >&2
	exit 1
}

SKIP_HEAVY="false"
while [[ $# -gt 0 ]]; do
	case "$1" in
	--skip-heavy) SKIP_HEAVY="true" ;;
	-h | --help)
		head -28 "$0" | tail -22
		exit 0
		;;
	*)
		die "unknown argument: $1 (try --skip-heavy or --help)"
		;;
	esac
	shift
done

if [[ "$(uname -s)" != "Linux" ]]; then
	die "$(uname -s) is not Linux - zyclanium is a Linux tool."
fi
if [[ $EUID -eq 0 ]]; then
	die "do not run this script with sudo (the build corrupts target/ ownership; the attach lanes are the only sudo surfaces and they are skipped here)."
fi

# ── phase 1: the eBPF toolchain bootstrap (idempotent) ────────────────
ok "phase 1/4: the eBPF toolchain bootstrap"
./scripts/dev/bootstrap-ebpf.sh

# ── phase 2: the release-tier build (the parity alias) ───────────────
ok "phase 2/4: the release-tier build (cargo pro-linux-amd64-v3-musl)"
cargo pro-linux-amd64-v3-musl --locked
BINARY="target/x86_64-unknown-linux-musl/pro-linux-amd64-v3-musl/zyclanium"
[[ -f "${BINARY}" ]] || die "the release-tier build produced no binary at ${BINARY}"
"${BINARY}" -V | head -2

# ── phase 3: the rootless self-test ──────────────────────────────────
if [[ "${SKIP_HEAVY}" = "true" ]]; then
	warn "phase 3/4: skipped (--skip-heavy)"
else
	ok "phase 3/4: the rootless self-test (scripts/supermassive/test.py)"
	python3 scripts/supermassive/test.py || die "the self-test battery failed - fix before installing"
fi

# ── phase 4: the hook wiring ─────────────────────────────────────────
ok "phase 4/4: the git-hook wiring"
./scripts/gate-keepers.sh >/dev/null # self-installs core.hooksPath=.githooks

# ── the menu ─────────────────────────────────────────────────────────
cat <<EOF

${GREEN}setup: green.${NC} The tree builds, the harness is green, the gates are wired.

Next steps (the one-click paths):
  ./scripts/package/install-on-my-machine.sh   # build + /usr/bin + verify
  sudo zyclanium attach                        # the oQs-ZADC (needs root; doctor first)
  zyclanium doctor                             # floor, BTF, bpffs, privileges - evidence-named

Maintenance (the mature family lanes, all one command each):
  ./scripts/dev/version-to.sh v<X.Y.Z>         # the version bump (siblings + locks + ledger)
  ./scripts/dev/update-deps.sh                 # refresh every committed Cargo.lock
  ./scripts/ci/supplychain-verdict.sh          # the RustSec sentinel over every lockfile

Ship:
  ./scripts/release/package-release.sh         # the dist tarball + checksums + proof
  cat PUBLISH-CHECKLIST.md                     # the owner's crates.io flip, step by step
EOF
