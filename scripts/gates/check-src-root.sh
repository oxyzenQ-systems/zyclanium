#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# SOURCE-ROOT CHECK (docs/RULES.md law 3)
#
# src/ carries exactly one file at its root: main.rs. Every other
# module lives in a directory with a mod.rs. No loose src/foo.rs.

set -euo pipefail
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
BAD=0

for f in "$REPO_ROOT"/src/*.rs; do
	name="$(basename "$f")"
	if [ "$name" != "main.rs" ]; then
		echo "src-root violation: $f (only main.rs may live at src/ root)"
		BAD=$((BAD + 1))
	fi
done

if [ "$BAD" -gt 0 ]; then
	echo "src-root check: $BAD violation(s)"
	exit 1
fi
echo "src-root check: ok"
