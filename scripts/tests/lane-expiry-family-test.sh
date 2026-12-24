#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# The lane-expiry family test (the zylaxion shape, M0a edition): unit
# tests of the expiry regex family and its guards. The regex is the
# contract the lane-janitor and the Dragon Guard both walk - a wrong
# regex would close real PRs or spare stale lanes. These tests pin
# the family shape with positive and negative cases, no network.

set -euo pipefail
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "${REPO_ROOT}"

# The family regex, imported verbatim from scripts/ci/lane-expiry.sh
# (the one-implementation law: the test walks the shipped bytes).
FAMILY_REGEX="$(grep -m1 "^LANE_FAMILY_REGEX=" scripts/ci/lane-expiry.sh | sed "s/^LANE_FAMILY_REGEX='//; s/'$//")"
[ -n "${FAMILY_REGEX}" ] || {
	echo "lane-expiry-family-test: could not extract the family regex from scripts/ci/lane-expiry.sh"
	exit 2
}
echo "family regex under test: ${FAMILY_REGEX}"

PASS=0
FAIL=0
t() { # t <expect-match:0/1> <branch-name>
	if echo "$2" | grep -qE "${FAMILY_REGEX}"; then
		matched=0
	else
		matched=1
	fi
	if [ "${matched}" -eq "$1" ]; then
		echo "  [PASS] $2"
		PASS=$((PASS + 1))
	else
		echo "  [FAIL] $2 (expected match=$1, got match=${matched})"
		FAIL=$((FAIL + 1))
	fi
}

# positive family: the dated weekly lane names
t 0 "chore/deps-weekly-2026-12-24"
t 0 "chore/deps-weekly-2026-01-01"
# negative: everything a wrong regex would wrongly sweep
t 1 "chore/deps-weekly-not-a-date"
t 1 "chore/deps-weekly"
t 1 "chore/not-deps-2026-12-24"
t 1 "feat/add-fuzz-lane"
t 1 "main"

echo "lane-expiry-family-test: ${PASS} pass, ${FAIL} fail"
[ ${FAIL} -eq 0 ]
