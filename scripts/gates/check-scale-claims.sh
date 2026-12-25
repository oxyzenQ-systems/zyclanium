#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
#
# The ZX13 gate: scale claims must carry their qualifier. A bare
# "supports 100M cores" (or "trillions of events") without the
# "design target"/"tested at" anchoring is a gimmick claim - the
# exact thing this project refuses. This gate greps the docs and
# the README for the headline numbers and FAILS any that appear
# unqualified on their line.
#
# The law: every line mentioning 100M cores, 100M+ cores, a
# million-plus core figure, or trillions of events must ALSO
# contain "design target" or "tested" on the same line (the
# qualifier can be either, both are honest - the first says "we
# built for it", the second says "we ran it").
set -Eeuo pipefail
cd "$(dirname "$0")/../.."

# The headline-scale patterns (case-insensitive).
PATTERNS=(
	'100M\+? cores'
	'[0-9]+ million cores'
	'trillions of events'
)
# The honest qualifiers (at least one must ride the same line).
QUALIFIERS='design|goal|target|tested|simulated|untested|labeled|no performance claim|not claimed'

STATUS=0
CHECKED=0
for file in README.md docs/*.md; do
	[ -f "$file" ] || continue
	for pattern in "${PATTERNS[@]}"; do
		# The offending lines: the scale number with neither a
		# same-line NOR an adjacent-line qualifier (the docs wrap
		# their paragraphs; the qualifier may ride the next line).
		while IFS=: read -r lineno line; do
			[ -n "$line" ] || continue
			CHECKED=$((CHECKED + 1))
			# The claim's context: the line itself plus one line on
			# either side (the wrap window).
			ctx=$(sed -n "$((lineno - 1)),$((lineno + 1))p" "$file")
			if ! grep -qiE "$QUALIFIERS" <<<"$ctx"; then
				echo "scale claim without qualifier: $file:$lineno: $line" >&2
				STATUS=1
			fi
		done < <(grep -inE "$pattern" "$file" | grep -viE "$QUALIFIERS" || true)
	done
done

if [ "$STATUS" -ne 0 ]; then
	echo "scale claims check: FAIL - qualify the numbers (design target / tested at)" >&2
	exit 1
fi
echo "scale claims check: ok ($CHECKED headline lines, all qualified)"
