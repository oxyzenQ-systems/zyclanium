#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# The one-command eBPF toolchain bootstrap: installs the dated
# nightly pin (nightly-2026-09-18, rust-src included) and the
# pinned bpf-linker 0.11.1. Idempotent; safe to re-run.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
TOOLCHAIN_FILE="${REPO_ROOT}/ebpf/rust-toolchain.toml"
LOCAL_BIN="${HOME}/.local/bin"

# The pin comes from the repo's own toolchain file (single source).
PIN="$(sed -n 's/^channel = "\(.*\)"$/\1/p' "$TOOLCHAIN_FILE" | head -n 1)"
if [ -z "$PIN" ]; then
	echo "bootstrap-ebpf: cannot read the pin from ${TOOLCHAIN_FILE}" >&2
	exit 1
fi
echo "bootstrap-ebpf: ensuring ${PIN} (rust-src) and bpf-linker 0.11.1"

command -v rustup >/dev/null 2>&1 || {
	echo "bootstrap-ebpf: rustup is missing. install it first: https://rustup.rs" >&2
	exit 1
}

rustup toolchain list | grep -q "^${PIN}" || \
	rustup toolchain install "${PIN}" --profile minimal --component rust-src --component rustfmt

if ! command -v bpf-linker >/dev/null 2>&1; then
	bash "${SCRIPT_DIR}/install-bpf-linker.sh"
	case ":${PATH}:" in
	*":${LOCAL_BIN}:"*) ;;
	*) echo "bootstrap-ebpf: add ${LOCAL_BIN} to PATH (the linker landed there)" >&2 ;;
	esac
fi

echo "bootstrap-ebpf: prerequisites ready"
# the stable pin beside the nightly: read, never hardcoded
STABLE="$(sed -n 's/^channel = "\(.*\)"$/\1/p' "${SCRIPT_DIR}/../../rust-toolchain.toml" | head -1)"
rustup toolchain list | grep -E "^${PIN}|^${STABLE}" || true
bpf-linker --version
