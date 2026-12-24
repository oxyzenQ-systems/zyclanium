#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# FILE PERMISSION GUARD
#
# Owner rule: tracked files are 644; tracked executables (scripts
# with a shebang) are 755; directories are 755. Anything else fails.

set -euo pipefail
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
BAD=0

while IFS= read -r -d '' file; do
	mode="$(stat -c '%a' "$file")"
	head -c2 "$file" | grep -q '#!' && want=755 || want=644
	if [ "$mode" != "$want" ]; then
		echo "permission: $file is $mode, want $want"
		BAD=$((BAD + 1))
	fi
done < <(cd "$REPO_ROOT" && git ls-files -z 2>/dev/null)

if [ "$BAD" -gt 0 ]; then
	echo "permission check: $BAD violation(s)"
	exit 1
fi
echo "permission check: ok"
