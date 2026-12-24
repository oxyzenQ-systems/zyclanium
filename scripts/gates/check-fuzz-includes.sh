#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# FUZZ INCLUDE LAW GATE (night-masterzen-1, the zejtron
# check-fuzz-includes shape): every fuzz target must reach the code
# it protects through #[path] includes of REAL src/ files - the
# same-bytes law. A harness that copies grammar or invents its own
# parser proves nothing about the binary. Two checks:
#   1. every #[path = "..."] in fuzz/fuzz_targets/ resolves to a
#      tracked file under src/
#   2. every target file carries at least one such include (a
#      target that includes nothing tests nothing the binary ships)

set -euo pipefail
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_ROOT"

BAD=0

while IFS= read -r -d '' target; do
	includes=$(grep -c '#\[path' "$target" || true)
	if [ "$includes" -eq 0 ]; then
		echo "fuzz-includes: $target includes no src/ file - what does it even test?"
		BAD=$((BAD + 1))
	fi
	while IFS= read -r -d '' inc; do
		resolved="$(python3 - "$target" "$inc" <<'PY'
import os, sys
target, inc = sys.argv[1], sys.argv[2]
print(os.path.normpath(os.path.join(os.path.dirname(target), inc)))
PY
)"
		if [[ "${resolved}" != src/* ]]; then
			echo "fuzz-includes: $target includes '${inc}' which resolves outside src/ (${resolved})"
			BAD=$((BAD + 1))
		elif ! git ls-files --error-unmatch "${resolved}" >/dev/null 2>&1; then
			echo "fuzz-includes: $target includes '${inc}' -> ${resolved} which is NOT tracked"
			BAD=$((BAD + 1))
		fi
	done < <(grep -oP '#\[path\s*=\s*"\K[^"]+' "$target" | tr '\n' '\0')
done < <(git ls-files -z -- 'fuzz/fuzz_targets/*.rs')

if [ "$BAD" -eq 0 ]; then
	echo "fuzz-includes: every harness compiles the src/ bytes the binary ships"
	exit 0
fi
echo "fuzz-includes: ${BAD} violation(s) - the same-bytes law is the lane's only worth"
exit 1
