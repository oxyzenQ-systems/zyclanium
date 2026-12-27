#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# Uninstall zyclanium: kernel enforcement first, then every on-disk
# artifact (the zyntralium uninstall.sh template order contract,
# M0a scale).
#
# The order is the contract: removing the binary while the oQs-engine is
# still attached leaves eBPF pins under /sys/fs/bpf/zyclanium - the
# oQs-engine keeps firing with no tool left to sweep it. So before any
# file is deleted, the script checks the pin directory; when pins
# exist and a zyclanium binary is still available, it runs
# `zyclanium detach` (root) and verifies the pins are gone. When no
# binary is available, it says exactly what is still planted and
# how to clear it by hand. Never silent, never a trap.
#
# Auto-detects and removes from:
#   binary:   /usr/bin/zyclanium, ~/.local/bin/zyclanium
#   pins:     /sys/fs/bpf/zyclanium/ (the attach lane's estate)
#
# Postconditions are verified: every path this script removed is
# checked gone afterwards, any failed removal is reported and
# reflected in the exit status - a green run means clean. Bootstrap
# host tools are NOT touched: bpf-linker and the dated nightly pin
# serve any future from-source build; the final note names them.
#
# Usage:
#   ./scripts/package/uninstall.sh          # user install + pins
#   ./scripts/package/uninstall.sh --system # /usr/bin lane (sudo
#                                            # only where needed)

set -uo pipefail

PIN_DIR="/sys/fs/bpf/zyclanium"
FAILED=0

say() { echo "uninstall: $*"; }
fail() { echo "uninstall: FAIL: $*" >&2; FAILED=1; }

# ── 1. kernel enforcement first ────────────────────────────────────────
if [ -d "${PIN_DIR}" ] && [ -n "$(ls -A "${PIN_DIR}" 2>/dev/null)" ]; then
	BIN=""
	if command -v zyclanium >/dev/null 2>&1; then
		BIN="$(command -v zyclanium)"
	elif [ -x "${HOME}/.local/bin/zyclanium" ]; then
		BIN="${HOME}/.local/bin/zyclanium"
	elif [ -x /usr/bin/zyclanium ]; then
		BIN="/usr/bin/zyclanium"
	fi
	if [ -n "${BIN}" ]; then
		say "the oqs_engine is still planted - sweeping it before any file goes"
		if sudo "${BIN}" detach; then
			[ -z "$(ls -A "${PIN_DIR}" 2>/dev/null)" ] && say "pins swept clean" || fail "detach returned but pins remain under ${PIN_DIR}"
		else
			fail "detach failed - the pins remain under ${PIN_DIR}; clear by hand: sudo rm -f ${PIN_DIR}/*"
		fi
	else
		fail "pins exist under ${PIN_DIR} but no zyclanium binary is left to sweep them; clear by hand: sudo rm -f ${PIN_DIR}/*"
	fi
else
	say "no pins under ${PIN_DIR} - the kernel side is already clean"
fi

# ── 2. the on-disk artifacts ───────────────────────────────────────────
remove_path() {
	local p="$1" mode="$2"
	if [ -e "${p}" ]; then
		if [ "${mode}" = "system" ]; then
			sudo rm -f "${p}" || { fail "could not remove ${p}"; return; }
		else
			rm -f "${p}" || { fail "could not remove ${p}"; return; }
		fi
		[ -e "${p}" ] && fail "${p} still exists after removal" || say "removed ${p}"
	else
		say "not present: ${p}"
	fi
}

case "${1:-}" in
--system)
	say "the --system lane (/usr/bin)"
	remove_path /usr/bin/zyclanium system
	;;
"")
	remove_path "${HOME}/.local/bin/zyclanium" user
	;;
*)
	echo "usage: $0 [--system]" >&2
	exit 2
	;;
esac

# ── 3. the bootstrap note (never removed) ─────────────────────────────
say "bootstrap tools left in place (they serve any future build):"
say "  bpf-linker in ~/.local/bin, the dated nightly + 1.98.1 toolchains (rustup)"
say "  remove by hand if wanted: rustup toolchain uninstall nightly-2026-09-18"

if [ "${FAILED}" -ne 0 ]; then
	echo "uninstall: the run is NOT clean - see the FAIL lines above" >&2
	exit 1
fi
say "clean - nothing zyclanium remains"
