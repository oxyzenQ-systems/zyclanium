#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# EVIDENCE MANIFEST GUARD (night-focus-1, the ZX4 CI arm)
#
# The manifest's own law says it travels with the tree it describes
# (night-init-engine-2); until this gate that discipline was manual
# across the estate - the depth audit's finding. This is the
# enforcement: regenerate the manifest from the tracked tree and
# hold it against the committed one.
#
#   1. the committed manifest must cover the tree it sits in:
#      sha256sum -c answers every row OK (a drifted file fails by
#      name);
#   2. the generator must reproduce the committed manifest byte for
#      byte (a stale manifest - the tree changed, the manifest did
#      not - fails with the diff).
#
# The heal is the ritual itself: run
# scripts/dev/generate-evidence-manifests.sh and commit the manifest
# together with the tree it describes.

set -euo pipefail
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_ROOT"

MANIFEST="IP-EVIDENCE/manifests/SHA256SUMS"
[ -f "$MANIFEST" ] || {
	echo "evidence-manifest: FAIL - ${MANIFEST} is missing" >&2
	exit 1
}

# 1. the committed manifest covers the tree.
BADCOUNT="$(sha256sum -c "$MANIFEST" 2>/dev/null | grep -cv ": OK$" || true)"
if [ "$BADCOUNT" != "0" ]; then
	echo "evidence-manifest: FAIL - ${BADCOUNT} row(s) do not match the tree (the files drifted from the manifest)"
	echo "  heal: run scripts/dev/generate-evidence-manifests.sh and commit the manifest with the tree"
	exit 1
fi

# 2. the generator reproduces the committed manifest (the guard
# leaves the tree exactly as it found it).
SAVED="$(mktemp)"
trap 'rm -f "$SAVED"' EXIT
cp "$MANIFEST" "$SAVED"
bash scripts/dev/generate-evidence-manifests.sh >/dev/null 2>&1
if ! cmp -s "$MANIFEST" "$SAVED"; then
	# restore the committed bytes first - the failure message is the
	# deliverable, not a dirty tree
	cp "$SAVED" "$MANIFEST"
	echo "evidence-manifest: FAIL - the committed manifest is stale: the generator produces different bytes"
	echo "  heal: run scripts/dev/generate-evidence-manifests.sh and commit the manifest with the tree"
	exit 1
fi
cp "$SAVED" "$MANIFEST"
echo "evidence-manifest: ok - the manifest matches the tree and the generator reproduces it"
