#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# ZYCLANIUM README PRICE-PARITY GATE (night-masterzen-1, the
# zylaxion F4 shape re-pointed for the zejtron-aligned ladder)
#
# zyclanium keeps the zejtron README shape: the Commercial Licensing
# section carries the tier table with figures, and COMMERCIAL_LICENSE.md
# is the legal home of the ladder. Two homes means one drift class:
# a price move that edits only one file lies in the other. This gate
# holds the parity: every CURRENT tier figure must appear in BOTH
# files' tables, and README must carry NO figure outside the current
# ladder (a retired figure re-echoed in README is the same drift
# class - history lives in COMMERCIAL_LICENSE.md's revision ledger
# only).
#
# Usage: bash scripts/gates/check-readme-prices.sh

set -euo pipefail
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_ROOT"

# shellcheck source=scripts/lib/ux_palette.sh
. "$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/lib/ux_palette.sh"

README="README.md"
LICENSE="COMMERCIAL_LICENSE.md"

# The current ladder (the zejtron-aligned tiers, one entry per figure).
# The Personal tier is Free - no figure, nothing to echo.
CURRENT_FIGURES=('$1,899' '$9,999' '$49,999' '$99,999' '$169,999' '$34,000')

# Retired + historical figures: allowed ONLY in the license file's
# revision ledger. Any of these in README is a stale echo.
RETIRED_FIGURES=('$99' '$2,499' '$5,199' '$9,199' '$14,990' '$20,199' '$110,199' '$149,999' '$249,999' '$299,998' '$49,999.80' '$399,998' '$499,998' '$749,997' '$1,499,990' '$449,997' '$749,995' '$299,998.40')

VIOLATIONS=0

# 1. every current figure present in both tables
for fig in "${CURRENT_FIGURES[@]}"; do
	for f in "$README" "$LICENSE"; do
		if ! grep -qF -- "$fig" "$f"; then
			echo -e "${RED}PRICE PARITY: $fig missing from $f (the ladder must read identically in both tables)${NC}"
			VIOLATIONS=$((VIOLATIONS + 1))
		fi
	done
done

# 2. no retired figure echoed in README (anchored so a longer figure
#    can never match: the figure must be followed by a non-digit)
for fig in "${RETIRED_FIGURES[@]}"; do
	if grep -qE "$(printf '%s' "$fig" | sed 's/[]\\.$*[]/\\&/g')[^0-9.,]|$fig$" "$README"; then
		echo -e "${RED}PRICE ECHO in $README (retired figure: $fig - history lives in the license revision ledger only)${NC}"
		VIOLATIONS=$((VIOLATIONS + 1))
	fi
done

if [ "$VIOLATIONS" -eq 0 ]; then
	echo "OK: README and COMMERCIAL_LICENSE.md read the same ladder, and README carries no retired figure"
	exit 0
fi
echo -e "${RED}FAIL: $VIOLATIONS pricing parity violation(s) - one ladder, two homes, zero drift${NC}"
exit 1
