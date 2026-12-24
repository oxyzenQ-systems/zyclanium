#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# FILE SIZE CAP GUARD (the RULES.md file-size law, the zyntralium
# check-loc shape at M0a scale)
#
# Rust sources cap at 600 lines (a file past the cap is a design
# bug: split the concern, never raise the cap). scripts cap at
# 500. a violation is a red gate, never a warning.

set -euo pipefail
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_ROOT"

BAD=0

# Rust sources: src/ and ebpf/src/, tracked files only
while IFS= read -r -d '' f; do
	lines=$(wc -l <"$f")
	if [ "$lines" -gt 600 ]; then
		echo "loc: $f is $lines lines (cap 600) - split the concern"
		BAD=$((BAD + 1))
	fi
done < <(git ls-files -z -- 'src/*.rs' 'src/**/*.rs' 'ebpf/src/*.rs' 'ebpf/src/**/*.rs' 2>/dev/null)

# Scripts: shell and python under scripts/
while IFS= read -r -d '' f; do
	lines=$(wc -l <"$f")
	if [ "$lines" -gt 500 ]; then
		echo "loc: $f is $lines lines (cap 500) - extract a lib/ module or split the lane"
		BAD=$((BAD + 1))
	fi
done < <(git ls-files -z -- 'scripts/*.sh' 'scripts/**/*.sh' 'scripts/*.py' 'scripts/**/*.py' 2>/dev/null)

if [ "$BAD" -gt 0 ]; then
	echo "loc check: $BAD violation(s)"
	exit 1
fi
echo "loc check: ok (rust cap 600, scripts cap 500)"
