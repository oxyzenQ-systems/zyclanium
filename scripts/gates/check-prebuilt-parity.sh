#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# ZYCLANIUM PREBUILT eBPF PARITY CHECK (NIGHT-ask-2)
#
# Guards the ebpf-prebuilt/ lane - the maintainer-built eBPF object that
# a registry tarball ships and the release lane embeds (provenance:
# ebpf-prebuilt/manifest.toml).
#
# The structural rows, checked here with the stdlib alone:
#   1. The manifest exists and parses as TOML.
#   2. The object exists and is a structurally sane ELF (magic + the
#      ELF64 header length). A missing or truncated object would make
#      the prebuilt build panic on every build of the lane.
#   3. The manifest's size row equals the object's size on disk, and
#      its toolchain row equals the pin ebpf/rust-toolchain.toml
#      declares.
#
# The hash rows - the object's BLAKE3 against its manifest row, and the
# ebpf/ tree pin against the live tree - are BLAKE3 over the crate's
# own std-only implementation, so they are enforced by the parity
# tests in src/ebpf/prebuilt.rs, which ride every `cargo test`
# (`cargo test ebpf::prebuilt`). This gate names them; it does not
# re-implement the hash in a second language, because two
# implementations of one pin can drift apart.
#
# Usage: bash scripts/gates/check-prebuilt-parity.sh

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_ROOT"

PREBUILT_DIR="ebpf-prebuilt"
MANIFEST="${PREBUILT_DIR}/manifest.toml"
OBJECT="${PREBUILT_DIR}/zyclanium-ebpf.o"
FAILED=0

fail() {
	echo "FAIL: $*"
	FAILED=$((FAILED + 1))
}

pass() {
	echo "PASS: $*"
}

# ── 1. the manifest exists and parses ─────────────────────────────
if [ ! -f "$MANIFEST" ]; then
	fail "ebpf-prebuilt/manifest.toml is missing - regenerate with ./scripts/release/refresh-prebuilt.sh"
else
	if python3 -I -c 'import sys, tomllib; tomllib.load(open(sys.argv[1], "rb"))' "$MANIFEST" 2>/dev/null; then
		pass "manifest present and parses as TOML (${MANIFEST})"
	else
		fail "the manifest does not parse as TOML"
	fi
fi

# ── 2. the object exists and is a structurally sane ELF ───────────
if [ ! -f "$OBJECT" ]; then
	fail "${OBJECT} is missing - regenerate with ./scripts/release/refresh-prebuilt.sh"
else
	magic="$(head -c 4 "$OBJECT" | od -An -tx1 | tr -d ' \n')"
	if [ "$magic" != "7f454c46" ]; then
		fail "${OBJECT} is not an ELF file (magic ${magic})"
	else
		size="$(stat -c%s "$OBJECT")"
		if [ "$size" -lt 64 ]; then
			fail "${OBJECT} is only ${size} bytes - too short for an ELF64 header"
		else
			pass "the object is a structurally sane ELF (${size} bytes)"
		fi
	fi
fi

# ── 3. the size row and the toolchain row match the tree ──────────
if [ -f "$MANIFEST" ] && [ -f "$OBJECT" ]; then
	want_size="$(awk '/^size = /{print $3; exit}' "$MANIFEST")"
	got_size="$(stat -c%s "$OBJECT")"
	if [ -z "$want_size" ]; then
		fail "the manifest carries no size row"
	elif [ "$want_size" != "$got_size" ]; then
		fail "object size drift: manifest ${want_size}, disk ${got_size}"
	else
		pass "the object's size matches its manifest row (${got_size} bytes)"
	fi

	want_toolchain="$(awk -F'"' '/^toolchain = /{print $2; exit}' "$MANIFEST")"
	got_toolchain="$(awk -F'"' '/^[[:space:]]*channel = /{print $2; exit}' ebpf/rust-toolchain.toml)"
	if [ -z "$want_toolchain" ]; then
		fail "the manifest carries no toolchain row"
	elif [ "$want_toolchain" != "$got_toolchain" ]; then
		fail "manifest toolchain lags ebpf/rust-toolchain.toml (${want_toolchain} vs ${got_toolchain})"
	else
		pass "the manifest toolchain matches the ebpf/ pin (${got_toolchain})"
	fi
fi

if [ "$FAILED" -eq 0 ]; then
	echo "OK: ebpf-prebuilt lane in parity (structure); the BLAKE3 rows ride cargo test ebpf::prebuilt"
	exit 0
else
	echo "FAIL: ${FAILED} prebuilt-parity failure(s) - the prebuilt lane is not shippable"
	exit 1
fi
