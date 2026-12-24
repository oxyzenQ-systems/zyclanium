#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# ZYCLANIUM CLA/DCO ACCEPTANCE GATE (night-init-engine-2, the
# zyntralium cla-dco-gate.sh template port)
#
# The legal foundation the dual-license offer stands on is the CLA
# (CLA.md) - and "philosophy that is not enforced by a gate is a
# wish" (docs/PHILOSOPHY.md). Before this gate the acceptance was
# verified by nothing: a PR without a sign-off or an agreeing
# comment could merge, and the contribution never accepted the CLA
# - a chain-of-title hole for the commercial relicensing of that
# code. This gate closes it: every pull request must carry ONE of
# the two acceptance options CLA.md names -
#
#   1. a Signed-off-by: line on EVERY commit (DCO style), or
#   2. the author's own comment "I have read the CLA and I agree"
#      (case-insensitive, whitespace-normalized) on the PR thread
#      or in the PR body.
#
# Exemptions, by design: the owner's own PRs (the licensor needs no
# CLA with itself), bot-authored PRs (a bot cannot accept legal
# terms), and the cla-exempt label (the owner-granted lane for the
# rare human PR that needs it - grant it deliberately, a labeled PR
# rides without the CLA check).
#
# Two modes, one verdict function:
#   live (CI):   PR_NUMBER + GH_TOKEN (+ GITHUB_REPOSITORY) in the
#                environment; gh api fetches the PR, its commits,
#                and its comments into a work dir, then the verdict
#                runs over the same JSON shapes the self-test drives.
#   --self-test: builds the fixture matrix in a temp dir and runs
#                the identical verdict function over every case -
#                the gate's own proof it is not vacuous - then the
#                live-mode dress rehearsal drives the whole script
#                in live mode through a stubbed gh under a
#                controlled TMPDIR: the verdict's own exit code must
#                survive live()'s EXIT trap and the work dir must be
#                cleaned on both the pass and the red lane.
#
# Usage:
#   bash scripts/ci/cla-dco-gate.sh               # live mode (CI)
#   bash scripts/ci/cla-dco-gate.sh --self-test   # the verdict matrix

set -euo pipefail

# The acceptance comment CLA.md names - matched case-insensitively
# with whitespace squeezed (the contributor's phrasing must carry
# the exact words, never the exact casing).
ACCEPTANCE="i have read the cla and i agree"

# Exempt owner logins - the licensor party of the CLA itself.
OWNER_LOGINS="rezky_nightky oxyzenQ"

# The exemption label - the owner-granted lane.
EXEMPT_LABEL="cla-exempt"

# The live-mode EXIT trap runs after `live()` returns. Keep its path at
# script scope so `set -u` cannot invalidate a function-local variable
# before cleanup runs.
CLA_DCO_TMP_DIR=""

# ── the verdict function ────────────────────────────────────────────
# Reads pr.json, commits.json, comments.json from $1 and decides.
gate_verdict() {
	local dir="$1"
	local author body unsigned count i msg sha

	author="$(jq -r '.user.login' "${dir}/pr.json")"

	# Exemption 1: the owner is the licensor.
	for owner in $OWNER_LOGINS; do
		if [ "$author" = "$owner" ]; then
			echo "[PASS] owner PR (${author}): the licensor needs no CLA with itself"
			return 0
		fi
	done

	# Exemption 2: bots cannot accept legal terms.
	if [[ "$author" == *'[bot]' ]]; then
		echo "[PASS] bot PR (${author}): a bot cannot accept legal terms"
		return 0
	fi

	# Exemption 3: the owner-granted label lane.
	if jq -e --arg label "$EXEMPT_LABEL" \
		'.labels | map(.name) | index($label) != null' \
		"${dir}/pr.json" >/dev/null; then
		echo "[PASS] ${EXEMPT_LABEL} label: the owner-granted exemption lane"
		return 0
	fi

	# Acceptance option 1: the DCO sign-off on every commit.
	count="$(jq 'length' "${dir}/commits.json")"
	unsigned=0
	for ((i = 0; i < count; i++)); do
		msg="$(jq -r ".[${i}].commit.message" "${dir}/commits.json")"
		if ! grep -qE '^Signed-off-by: .+ <.+@.+>$' <<<"$msg"; then
			sha="$(jq -r ".[${i}].sha" "${dir}/commits.json")"
			echo "  missing Signed-off-by: commit ${sha:0:12}"
			unsigned=$((unsigned + 1))
		fi
	done
	if [ "$unsigned" -eq 0 ]; then
		echo "[PASS] DCO sign-off: every commit carries a Signed-off-by line"
		return 0
	fi

	# Acceptance option 2: the author's own agreeing comment or body.
	body="$(jq -r '.body // ""' "${dir}/pr.json")"
	if [ -n "$(normalize <<<"$body" | grep -F "$ACCEPTANCE" || true)" ]; then
		echo "[PASS] CLA acceptance: the PR body carries the agreeing words"
		return 0
	fi
	if author_commented_acceptance "${dir}" "$author"; then
		echo "[PASS] CLA acceptance: the author commented the agreeing words on the PR"
		return 0
	fi

	echo "::error::CLA/DCO acceptance missing on ${author}'s PR: ${unsigned} commit(s) lack Signed-off-by and no agreeing comment by the author"
	echo "[FAIL] no CLA/DCO acceptance - add one of the two options CLA.md names:"
	echo "       1. git commit --amend -s on every unsigned commit (git rebase --signoff <base> for a series)"
	echo "       2. comment exactly: I have read the CLA and I agree"
	return 1
}

normalize() {
	tr '[:upper:]' '[:lower:]' | tr -s '[:space:]' ' '
}

author_commented_acceptance() {
	local dir="$1" author="$2" n i commenter text
	n="$(jq 'length' "${dir}/comments.json")"
	for ((i = 0; i < n; i++)); do
		commenter="$(jq -r ".[${i}].user.login" "${dir}/comments.json")"
		[ "$commenter" = "$author" ] || continue
		text="$(jq -r ".[${i}].body" "${dir}/comments.json")"
		if [ -n "$(normalize <<<"$text" | grep -F "$ACCEPTANCE" || true)" ]; then
			return 0
		fi
	done
	return 1
}

# ── self-test mode: the fixture matrix ──────────────────────────────
self_test() {
	local tmp fail_count=0 pass_count=0
	tmp="$(mktemp -d)"
	trap 'rm -rf "$tmp"' RETURN

	fixture() { # name author labels_json body commits_json comments_json expect
		local name="$1" author="$2" labels="$3" body="$4" commits="$5" comments="$6" expect="$7"
		local dir="${tmp}/${name}"
		mkdir -p "$dir"
		printf '{"user":{"login":"%s"},"body":%s,"labels":%s}\n' \
			"$author" "${body:-null}" "$labels" >"${dir}/pr.json"
		printf '%s' "$commits" >"${dir}/commits.json"
		printf '%s' "$comments" >"${dir}/comments.json"
		local out rc=0
		out="$(gate_verdict "$dir")" || rc=$?
		if [ "$rc" -eq 0 ] && [ "$expect" = pass ]; then
			echo "  PASS-case ${name}: $(echo "$out" | head -1)"
			pass_count=$((pass_count + 1))
		elif [ "$rc" -ne 0 ] && [ "$expect" = fail ]; then
			echo "  FAIL-case ${name}: verdict red as expected"
			pass_count=$((pass_count + 1))
		else
			echo "  UNEXPECTED ${name}: expected ${expect}, got rc=${rc}"
			fail_count=$((fail_count + 1))
		fi
	}

	local signed='[{"sha":"aaaa1111aaaa","commit":{"message":"fix: one\n\nSigned-off-by: Dev <dev@example.com>"}}]'
	local unsigned='[{"sha":"bbbb2222bbbb","commit":{"message":"fix: no sign-off here"}}]'
	local mixed='[{"sha":"cccc3333cccc","commit":{"message":"fix: signed\n\nSigned-off-by: Dev <dev@example.com>"}},{"sha":"dddd4444dddd","commit":{"message":"fix: unsigned"}}]'
	local empty_comments='[]'
	local accepted='[{"user":{"login":"dev"},"body":"I HAVE READ the CLA and I agree"}]'
	local stranger='[{"user":{"login":"someone-else"},"body":"I have read the CLA and I agree"}]'

	fixture owner-pr rezky_nightky '[]' 'null' "$unsigned" "$empty_comments" pass
	fixture owner-pr-2 oxyzenQ '[]' 'null' "$unsigned" "$empty_comments" pass
	fixture bot-pr 'dependabot[bot]' '[]' 'null' "$unsigned" "$empty_comments" pass
	fixture label-pr dev '[{"name":"cla-exempt"}]' 'null' "$unsigned" "$empty_comments" pass
	fixture signed-pr dev '[]' 'null' "$signed" "$empty_comments" pass
	fixture mixed-comment-pr dev '[]' 'null' "$mixed" "$accepted" pass
	fixture unsigned-fail dev '[]' 'null' "$unsigned" "$empty_comments" fail
	fixture comment-pr dev '[]' 'null' "$unsigned" "$accepted" pass
	fixture body-pr dev '[]' '"please merge, I have read the CLA and I agree"' "$unsigned" "$empty_comments" pass
	fixture stranger-fail dev '[]' 'null' "$unsigned" "$stranger" fail
	fixture mixed-no-comment-fail dev '[]' 'null' "$mixed" "$empty_comments" fail

	live_rehearsal "$signed" "$unsigned" || fail_count=$((fail_count + 1))
	echo "self-test: ${pass_count} passed, ${fail_count} failed (11 verdict cases + the live-mode dress rehearsal)"
	[ "$fail_count" -eq 0 ]
}

# ── the live-mode dress rehearsal ────────────────────────────────────
# The trap class, caught for good in the template: live()'s EXIT trap
# runs after live() returns, so a function-local path is unbound at
# that moment under `set -u` - the verdict's own exit code gets
# clobbered and the work dir leaks. The rehearsal drives the real
# script in live mode - a stubbed gh answering the three REST shapes
# from fixtures - under a controlled TMPDIR: the pass shape must
# exit 0, the red shape must exit 1, and the controlled TMPDIR must
# be empty after both lanes (no leak on either side).
live_rehearsal() {
	local signed="$1" unsigned="$2" stub ctl leaked rc pass_lanes=0 fail_lanes=0
	stub="$(mktemp -d)"
	ctl="$(mktemp -d)"
	mkdir -p "${stub}/bin"

	# The PR shape: a non-exempt author whose verdict rides the
	# commits and comments alone - exactly the two acceptance doors.
	printf '{"user":{"login":"dev"},"body":null,"labels":[]}\n' >"${stub}/pr.json"
	printf '[]' >"${stub}/comments.json"

	# The rehearsal's gh: no network, no token use - it answers the
	# three REST shapes live mode fetches, from the fixture dir the
	# harness placed beside it.
	cat >"${stub}/bin/gh" <<'STUB'
#!/usr/bin/env bash
set -u
for arg in "$@"; do
        case "$arg" in
        */pulls/*/commits) cat "${GH_STUB_FIXTURES}/commits.json"; exit 0 ;;
        */issues/*/comments) cat "${GH_STUB_FIXTURES}/comments.json"; exit 0 ;;
        */pulls/*) cat "${GH_STUB_FIXTURES}/pr.json"; exit 0 ;;
        esac
done
echo "the rehearsal's gh was called with no recognized path: $*" >&2
exit 3
STUB
	chmod 755 "${stub}/bin/gh"

	# The pass lane: the all-signed shape must carry its own verdict
	# out - exit 0, never the trap's clobbered 1 - and clean up.
	printf '%s' "$signed" >"${stub}/commits.json"
	if env TMPDIR="$ctl" PATH="${stub}/bin:$PATH" \
		PR_NUMBER=7 GH_TOKEN=stub-token GITHUB_REPOSITORY=owner/repo \
		GH_STUB_FIXTURES="$stub" bash "$0" >/dev/null 2>&1; then
		pass_lanes=$((pass_lanes + 1))
		echo "  rehearsal pass lane: exit 0 - the verdict's own code survived the trap"
	else
		fail_lanes=$((fail_lanes + 1))
		echo "  REHEARSAL-FAIL pass lane: exit was not 0 - the trap class (the verdict's own code clobbered)"
	fi
	leaked="$(ls -A "$ctl" 2>/dev/null || true)"
	if [ -n "$leaked" ]; then
		fail_lanes=$((fail_lanes + 1))
		echo "  REHEARSAL-FAIL pass lane: the work dir leaked (${leaked})"
	fi

	# The red lane: the unsigned shape must exit exactly 1 - the
	# verdict's own red, never the trap's - and still clean up.
	printf '%s' "$unsigned" >"${stub}/commits.json"
	rc=0
	env TMPDIR="$ctl" PATH="${stub}/bin:$PATH" \
		PR_NUMBER=7 GH_TOKEN=stub-token GITHUB_REPOSITORY=owner/repo \
		GH_STUB_FIXTURES="$stub" bash "$0" >/dev/null 2>&1 || rc=$?
	if [ "$rc" -eq 1 ]; then
		pass_lanes=$((pass_lanes + 1))
		echo "  rehearsal red lane: exit 1 - the verdict's own red, not the trap's"
	else
		fail_lanes=$((fail_lanes + 1))
		echo "  REHEARSAL-FAIL red lane: exit ${rc} - the verdict's red is 1, anything else is the trap class"
	fi
	leaked="$(ls -A "$ctl" 2>/dev/null || true)"
	if [ -n "$leaked" ]; then
		fail_lanes=$((fail_lanes + 1))
		echo "  REHEARSAL-FAIL red lane: the work dir leaked (${leaked})"
	fi

	rm -rf "$stub" "$ctl"
	echo "  rehearsal: ${pass_lanes} lane check(s) green, ${fail_lanes} failed"
	[ "$fail_lanes" -eq 0 ]
}

# ── live mode: fetch the PR shapes, then the same verdict ───────────
live() {
	for var in PR_NUMBER GH_TOKEN GITHUB_REPOSITORY; do
		if [ -z "${!var:-}" ]; then
			echo "::error::live mode needs ${var} in the environment (the CI workflow sets all three)"
			exit 2
		fi
	done
	CLA_DCO_TMP_DIR="$(mktemp -d)"
	trap 'rm -rf "$CLA_DCO_TMP_DIR"' EXIT
	gh api "repos/${GITHUB_REPOSITORY}/pulls/${PR_NUMBER}" >"${CLA_DCO_TMP_DIR}/pr.json"
	gh api --paginate "repos/${GITHUB_REPOSITORY}/pulls/${PR_NUMBER}/commits" >"${CLA_DCO_TMP_DIR}/commits.json"
	gh api --paginate "repos/${GITHUB_REPOSITORY}/issues/${PR_NUMBER}/comments" >"${CLA_DCO_TMP_DIR}/comments.json"
	echo "CLA/DCO gate: PR #${PR_NUMBER} - $(jq 'length' "${CLA_DCO_TMP_DIR}/commits.json") commit(s), $(jq 'length' "${CLA_DCO_TMP_DIR}/comments.json") comment(s)"
	gate_verdict "$CLA_DCO_TMP_DIR"
}

case "${1:-}" in
--self-test)
	self_test
	;;
"")
	live
	;;
*)
	echo "usage: $0 [--self-test]" >&2
	exit 2
	;;
esac
