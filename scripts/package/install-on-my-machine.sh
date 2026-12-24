#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# The personal install: build the release binary (musl, host
# native) and copy it to ~/.local/bin. Rootless until the final
# copy step needs nothing - it stays rootless entirely.

set -euo pipefail
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_ROOT"

DEST="${HOME}/.local/bin"
TARGET="x86_64-unknown-linux-musl"

command -v cargo >/dev/null 2>&1 || { echo "install: cargo missing"; exit 1; }
rustup target list --installed | grep -q "${TARGET}" || rustup target add "${TARGET}"

echo "install: building ${TARGET} release"
cargo build --release --locked --target "${TARGET}"

mkdir -p "${DEST}"
install -m 755 "target/${TARGET}/release/zyclanium" "${DEST}/zyclanium"
echo "install: ${DEST}/zyclanium"
"${DEST}/zyclanium" -V | head -2
