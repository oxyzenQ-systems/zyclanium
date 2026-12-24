#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# The pinned static bpf-linker installer (version 0.11.1, the
# lineage pin). Downloads the prebuilt binary for the host arch
# into ~/.local/bin. Fails loudly on a missing arch or a bad
# download; never falls back to an unpinned version.

set -euo pipefail

VERSION="0.11.1"
BASE="https://github.com/aya-rs/bpf-linker/releases/download"
LOCAL_BIN="${HOME}/.local/bin"
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

case "$(uname -m)" in
x86_64)
	ASSET="bpf-linker-x86_64-unknown-linux-musl.tar.zst"
	;;
aarch64)
	ASSET="bpf-linker-aarch64-unknown-linux-musl.tar.zst"
	;;
*)
	echo "install-bpf-linker: unsupported arch $(uname -m)" >&2
	exit 1
	;;
esac

mkdir -p "$LOCAL_BIN"
URL="${BASE}/v${VERSION}/${ASSET}"
echo "install-bpf-linker: fetching ${URL}"
curl -sSL -o "${TMP_DIR}/${ASSET}" "$URL"

# zstd may not exist on the host; python3 with zstandard is the
# fallback extractor (the release ships .tar.zst)
if command -v zstd >/dev/null 2>&1; then
	tar --zstd -xf "${TMP_DIR}/${ASSET}" -C "${TMP_DIR}"
elif python3 -c "import zstandard" 2>/dev/null; then
	python3 - "$TMP_DIR" "$ASSET" <<'PYEOF'
import sys, tarfile, zstandard
tmp, asset = sys.argv[1], sys.argv[2]
with open(f"{tmp}/{asset}", "rb") as fin, open(f"{tmp}/out.tar", "wb") as fout:
    zstandard.ZstdDecompressor().copy_stream(fin, fout)
with tarfile.open(f"{tmp}/out.tar") as tf:
    tf.extractall(tmp)
PYEOF
else
	echo "install-bpf-linker: need zstd or python3-zstandard to extract" >&2
	exit 1
fi

install -m 755 "${TMP_DIR}/bpf-linker" "${LOCAL_BIN}/bpf-linker"
"${LOCAL_BIN}/bpf-linker" --version
echo "install-bpf-linker: ${VERSION} installed to ${LOCAL_BIN}/bpf-linker"
