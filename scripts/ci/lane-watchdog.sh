#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only — zyclanium is a Linux resource monitor.
#
# THE LANE WATCHDOG (night-master-infra-1, the zylaxium alignment
# port of night-independent-7's post-ship witness): the merge itself rides
# the server-side auto-merge the ship armed - GitHub merges the green
# lane by its own ruleset evaluation. This watchdog is the fallback
# and the red seat. Inside its own wall it watches for BOTH endings
# of the lane pull request (the zero-parked-PR law):
#
#   - on MERGED it deletes the lane branch by its own hand (GitHub's
#     auto-delete setting never fires for a merge the job token
#     performs - the merged-lane linger fix), and, if the merge
#     commit carries no check runs, dispatches the estate gate onto
#     the base branch (a merge under the github-actions[bot]
#     identity may not fire the push lanes);
#   - on a CLOSED pull request another actor ended the lane - the
#     watchdog confirms and leaves;
#   - on a red required-check conclusion it closes the pull request,
#     deletes its branch, and fails loudly (CALL OWNER - a red head
#     can never merge);
#   - on a window timeout it exits green only when auto-merge still
#     stands armed server-side (the lane lands itself later and the
#     lane janitor owns the branch); a lane neither armed nor ended
#     is parked, and parked lanes fail visibly.
#
# The verdict reads every check run of the required name on the head
# and judges them as a set: any success is GREEN, any hard failure
# (failure, cancelled, timed_out, startup_failure) is RED, else
# PENDING. A single latest-run read races the duplicated reports the
# platform produces on one head (the ship's dispatch run and the
# pull_request event run share the check name) - the zylaxium estate's
# 2026-12-16 lane proved the shape live: the witness read the dispatch
# run's green while the pull_request run was still in flight, attempted the merge,
# and the ruleset answered BLOCKED. A green verdict merges directly
# only after three consecutive green polls (the auto-merge fallback);
# a refused direct merge is deferred, never fatal - the armed
# auto-merge owns the lane.
#
# Zero secrets: the watchdog rides the caller's token alone through
# the REST API and gh - it judges pull requests, not trees.
#
# Usage:
#   scripts/ci/lane-watchdog.sh
#
# Environment:
#   GH_TOKEN or GITHUB_TOKEN  the Actions job token
#   REPO                      the 'owner/name' repository
#   PR_NUMBER                 the lane pull request to watch
#   PR_BRANCH                 the lane head branch (the delete seat)
#   REQUIRED_CHECK            optional check name (default
#                             "build.sh check-all -q")
#   WITNESS_WINDOW            optional wall in seconds (default 1050)
#   POLL_INTERVAL             optional poll sleep (default 30)
#   GREEN_POLLS_REQUIRED      optional green polls before the direct
#                             merge fallback (default 3)
#
# Exit codes: 0 the lane ended (merged or closed) or auto-merge
# stands armed server-side; 1 the lane is red or parked (CALL OWNER);
# 2 usage.

set -Eeuo pipefail

if [[ $# -gt 0 ]]; then
	echo "error: this script takes no arguments" >&2
	exit 2
fi

: "${GH_TOKEN:?GH_TOKEN must be set}"
: "${REPO:?REPO must be set}"
: "${PR_NUMBER:?PR_NUMBER must be set}"
: "${PR_BRANCH:?PR_BRANCH must be set}"

REQUIRED_CHECK="${REQUIRED_CHECK:-build.sh check-all -q}"
WITNESS_WINDOW="${WITNESS_WINDOW:-1050}"
POLL_INTERVAL="${POLL_INTERVAL:-30}"
GREEN_POLLS_REQUIRED="${GREEN_POLLS_REQUIRED:-3}"

API="https://api.github.com/repos/${REPO}"
# The nested-name law: the REST branches endpoint does not resolve a
# nested branch name in its deletion path, while the git refs
# endpoint resolves every nested shape - the slash inside the dated
# lane family is URL-encoded so it survives the path.
ENCODED_BRANCH="${PR_BRANCH//\//%2F}"

green_polls=0
merged_sha=""
deadline=$(($(date +%s) + WITNESS_WINDOW))

while [ "$(date +%s)" -lt "$deadline" ]; do
	state="$(gh pr view "$PR_NUMBER" --repo "$REPO" --json state --jq '.state')"
	if [ "$state" = "MERGED" ]; then
		merged_sha="$(gh pr view "$PR_NUMBER" --repo "$REPO" \
			--json mergeCommit --jq '.mergeCommit.oid')"
		break
	fi
	if [ "$state" = "CLOSED" ]; then
		echo "watchdog: the pull request closed without a merge -"
		echo "watchdog: an actor already ended this lane; nothing to watch"
		exit 0
	fi
	head_sha="$(gh pr view "$PR_NUMBER" --repo "$REPO" \
		--json headRefOid --jq '.headRefOid')"
	# The dedup-safe verdict: every check run of the required name on
	# the head, judged as a set. The fetch is failure-tolerant: a
	# transient API error reads as pending and the next iteration
	# retries - a polling watchdog must not die on one dead answer.
	verdict="$(curl -s \
		-H "Authorization: Bearer ${GH_TOKEN}" \
		-H "Accept: application/vnd.github+json" \
		"${API}/commits/${head_sha}/check-runs?per_page=100" |
		jq -r --arg required "$REQUIRED_CHECK" '
			[.check_runs[] | select(.name == $required)] as $runs
			| if any($runs[]; .conclusion == "success") then "GREEN"
			  elif any($runs[]; .conclusion == "failure"
			      or .conclusion == "cancelled"
			      or .conclusion == "timed_out"
			      or .conclusion == "startup_failure") then "RED"
			  else "PENDING" end' \
			2>/dev/null || true)"
	verdict="${verdict:-PENDING}"
	case "$verdict" in
	GREEN)
		green_polls=$((green_polls + 1))
		if [ "$green_polls" -ge "$GREEN_POLLS_REQUIRED" ]; then
			# The direct-merge fallback: the ruleset evaluates a
			# direct merge identically, so a green lane the arming
			# missed still lands. A refusal is deferred, never
			# fatal: the armed auto-merge owns the lane.
			if merge_output="$(gh pr merge "$PR_NUMBER" --repo "$REPO" --rebase 2>&1)"; then
				echo "watchdog: merged directly (auto-merge did not fire): ${merge_output}"
			else
				echo "watchdog: direct merge deferred (auto-merge still pending): ${merge_output}"
			fi
		else
			echo "watchdog: required check green on ${head_sha:0:10}, waiting for auto-merge (poll ${green_polls})"
		fi
		;;
	RED)
		gh pr close "$PR_NUMBER" --repo "$REPO" || true
		code="$(curl -s -o /dev/null -w '%{http_code}' -X DELETE \
			-H "Authorization: Bearer ${GH_TOKEN}" \
			"${API}/git/refs/heads/${ENCODED_BRANCH}")"
		if [ "$code" = "204" ] || [ "$code" = "200" ]; then
			echo "watchdog: pull request #${PR_NUMBER} closed and ${PR_BRANCH} deleted"
		else
			echo "watchdog: pull request #${PR_NUMBER} closed; ${PR_BRANCH} delete answered HTTP ${code} - the lane janitor owns it"
		fi
		echo "::error::the required check concluded red on pull request #${PR_NUMBER} - closed and the branch deleted. CALL OWNER: read the red run, decide the sweep."
		exit 1
		;;
	*)
		echo "watchdog: required check pending on ${head_sha:0:10}"
		;;
	esac
	sleep "$POLL_INTERVAL"
done

# Wall elapsed: the lane may still land server-side. A standing
# auto-merge is a green exit (auto-merge needs no live workflow); a
# lane neither armed nor ended is parked, and parked lanes fail
# visibly (the zero-parked-PR law).
ending="$(gh pr view "$PR_NUMBER" --repo "$REPO" \
	--json state,autoMergeRequest \
	--jq 'if .state == "MERGED" then "merged"
	      elif .autoMergeRequest == null then "parked"
	      else "armed" end')"
if [ "$ending" = "merged" ]; then
	merged_sha="$(gh pr view "$PR_NUMBER" --repo "$REPO" \
		--json mergeCommit --jq '.mergeCommit.oid')"
elif [ "$ending" = "armed" ]; then
	echo "watchdog: window elapsed - auto-merge stays armed server-side;"
	echo "watchdog: pull request #${PR_NUMBER} merges itself when the required check concludes;"
	echo "watchdog: the lane janitor owns the branch from there"
	exit 0
else
	echo "::error::no lane ending inside the watchdog window and no auto-merge standing - the lane is parked. CALL OWNER."
	exit 1
fi

# The merged-lane linger fix: GitHub's auto-delete setting never
# fires for a merge the job token performs, so the branch is deleted
# here by the watchdog's own hand, while the run is still alive to
# see the merge. A refusal is loud, never fatal - the lane janitor's
# daily pass owns the branch from there.
echo "watchdog: pull request #${PR_NUMBER} merged at ${merged_sha}"
code="$(curl -s -o /dev/null -w '%{http_code}' -X DELETE \
	-H "Authorization: Bearer ${GH_TOKEN}" \
	"${API}/git/refs/heads/${ENCODED_BRANCH}")"
if [ "$code" = "204" ] || [ "$code" = "200" ]; then
	echo "watchdog: merged lane branch ${PR_BRANCH} deleted"
else
	echo "::warning::the merged lane branch ${PR_BRANCH} refused deletion (HTTP ${code}) - the lane janitor owns it"
fi

sleep 45
checks="$(curl -s -H "Authorization: Bearer ${GH_TOKEN}" \
	"${API}/commits/${merged_sha}/check-runs" |
	python3 -c 'import json,sys; print(json.load(sys.stdin).get("total_count") or 0)')"
if [ "${checks:-0}" -gt 0 ]; then
	echo "watchdog: ${checks} check run(s) already ride the merge commit"
	exit 0
fi
echo "watchdog: no check runs on the merge commit - dispatching the"
echo "watchdog: estate gate onto the base branch (a merge under the"
echo "watchdog: github-actions[bot] identity may not fire the push lanes)"
gh workflow run ci.yml --repo "$REPO" --ref "${BASE_BRANCH:-main}"
