#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# SPDX HEADER CHECK
#
# Scans all tracked code/config/script/doc files for the required
# license header. Fails if any file is missing the header or carries
# the wrong license identifier.
#
# Required (within the first 10 lines):
#   SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
#   SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# .md files carry the same pair in HTML comment form.
#
# Included: *.rs, *.py, *.sh, *.toml, *.yml, *.yaml, *.md
# Excluded: LICENSE (the AGPL text itself), CHANGELOG.md semantics
#   unchanged (still checked; only LICENSE is exempt), ebpf/Cargo.lock
#   and Cargo.lock (generated), ebpf/bpfel-unknown-none.json (data).

set -euo pipefail
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
MISSING=0
CHECKED=0

while IFS= read -r -d '' file; do
	case "$file" in
	./LICENSE|./Cargo.lock|./ebpf/Cargo.lock|./ebpf/bpfel-unknown-none.json)
		continue
		;;
	esac
	CHECKED=$((CHECKED + 1))
	if ! head -10 "$file" | grep -q "SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial"; then
		echo "MISSING/BAD SPDX header: $file"
		MISSING=$((MISSING + 1))
	fi
	if ! head -10 "$file" | grep -q "SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)"; then
		echo "MISSING copyright line: $file"
		MISSING=$((MISSING + 1))
	fi
done < <(cd "$REPO_ROOT" && git ls-files -z -- '*.rs' '*.py' '*.sh' '*.toml' '*.yml' '*.yaml' '*.md' 2>/dev/null)

if [ "$MISSING" -gt 0 ]; then
	echo "header check: $MISSING problem(s) across $CHECKED files"
	exit 1
fi
echo "header check: ok ($CHECKED files)"
