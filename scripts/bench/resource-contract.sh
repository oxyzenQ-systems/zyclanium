#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# The resource contract wrapper: resolve the binary the same way the
# contract engine does, run the python engine, print the verdict.
# The engine owns every bound and every row; this wrapper only picks
# the binary and relays the exit.

set -euo pipefail
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "${REPO_ROOT}"

for candidate in \
	"target/x86_64-unknown-linux-musl/pro-linux-amd64-v3-musl/zyclanium" \
	"target/x86_64-unknown-linux-musl/release/zyclanium"; do
	if [ -x "${candidate}" ]; then
		ZYCLANIUM_BIN="${candidate}"
		break
	fi
done
[ -n "${ZYCLANIUM_BIN:-}" ] || {
	echo "resource-contract: no release-tier binary found - run the build first" >&2
	exit 2
}
export ZYCLANIUM_BIN

python3 scripts/bench/resource-contract.py
