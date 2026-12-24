#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# THE EVIDENCE MANIFEST WRITER (night-init-engine-2, the zyntralium
# generate-evidence-manifests.sh template at M0a scale)
#
# The ONE WRITER of IP-EVIDENCE/manifests/SHA256SUMS: every file
# git tracks, hashed content+path in LC_ALL=C sort order, written
# only from real files (the IP-EVIDENCE law: only hash files that
# exist, never fabricate a checksum). The manifest travels one
# provenance commit at a time - run this after the tree changes,
# then commit the manifest with the tree it describes.
#
# The pinned anchor (IP-EVIDENCE/README.md's contract):
# GENESIS.md.sha256sum is stamped separately in the same commit as
# GENESIS.md itself; this script refuses to rewrite the anchor
# (a genesis file with a floating sidecar would be a provenance
# lie). It regenerates only the wholesale file manifest.

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_ROOT"

OUT="IP-EVIDENCE/manifests/SHA256SUMS"
[ -d "$(dirname "${OUT}")" ] || { echo "evidence: ${OUT}'s directory is missing" >&2; exit 1; }

# the manifest itself is never a member (a self-referential hash
# cannot exist), and neither is the genesis anchor (its own
# contract names its writer: the same commit as GENESIS.md)
TMP="$(mktemp)"
git ls-files -z | LC_ALL=C sort -z |
	grep -zv '^IP-EVIDENCE/manifests/SHA256SUMS$' |
	grep -zv '^GENESIS.md.sha256sum$' |
	xargs -0 -r sha256sum >"$TMP"

# never ship an empty manifest (a tree with no tracked files is a
# caller bug, not a manifest state)
[ -s "$TMP" ] || { echo "evidence: no tracked files hashed - refusing to write an empty manifest" >&2; rm -f "$TMP"; exit 1; }

mv "$TMP" "$OUT"
chmod 644 "$OUT" # mktemp's 600 must not ride the manifest (the permissions gate owns the law)
echo "evidence: $(wc -l <"$OUT") files hashed into ${OUT}"
echo "evidence: commit the manifest together with the tree it describes"
