#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# EMOJI SWEEP
#
# Owner rule: no emoji-class codepoints in ANY tracked text file.
# The detector covers the common emoji/symbol blocks. Pure English,
# boring and serious.

set -euo pipefail
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
HITS=0

while IFS= read -r -d '' file; do
	case "$file" in
	*.lock|./LICENSE)
		continue
		;;
	esac
	# emoji + misc symbols + dingbats + supplemental symbols +
	# variation selectors + regional indicators (flags)
	if LC_ALL=C grep -nP '[\x{1F300}-\x{1FAFF}\x{2600}-\x{27BF}\x{FE0F}\x{2190}-\x{21FF}\x{1F000}-\x{1F0FF}\x{1F100}-\x{1F2FF}]' "$file" 2>/dev/null; then
		echo "emoji/arrow sweep hit: $file"
		HITS=$((HITS + 1))
	fi
done < <(cd "$REPO_ROOT" && git ls-files -z 2>/dev/null)

if [ "$HITS" -gt 0 ]; then
	echo "emoji check: $HITS file(s) with hits"
	exit 1
fi
echo "emoji check: ok"
