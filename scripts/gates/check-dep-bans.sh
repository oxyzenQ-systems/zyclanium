#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# DEPENDENCY BAN CHECK
#
# The banned list (docs/RULES.md law 4). Fails if any banned crate
# appears as a direct dependency in any Cargo.toml in the tree.

set -euo pipefail
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
BANNED="serde serde_json tokio clap crossterm ratatui anyhow chrono"
HITS=0

while IFS= read -r -d '' manifest; do
	for crate in $BANNED; do
		# a direct dependency line: crate = "..." or crate = { ...
		if grep -qE "^${crate} *= *[\[{]" "$manifest"; then
			echo "banned dependency: $crate in $manifest"
			HITS=$((HITS + 1))
		fi
	done
done < <(cd "$REPO_ROOT" && git ls-files -z -- '**/Cargo.toml' 'Cargo.toml' 2>/dev/null)

if [ "$HITS" -gt 0 ]; then
	echo "dep ban check: $HITS violation(s)"
	exit 1
fi
echo "dep ban check: ok"
