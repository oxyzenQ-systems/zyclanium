#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#   (curl + jq are runner staples); not for Windows cmd.exe.
#
# ZYCLANIUM CI GATE FOR TAG-TRIGGERED LANES (night-init-engine-2, the
# zyntralium wait-for-ci.sh template ported to M0a scale)
#
# The collision class: the owner pushes the release commit and its
# tag together (git push origin main vX.Y.Z) - the tag pipeline
# starts while the branch CI (zyclanium - CI) is still running on
# the same SHA. Without this gate the release ships with zero
# serialization against the CI that verifies the code the tag
# points at. This script serializes the two: it polls the GitHub
# Actions API until the ci.yml push-run for the exact tagged SHA
# completes, then requires conclusion=success before the caller
# proceeds.
#
# The adaptation delta, honestly: the zyntralium template carries a
# NIGHT-dinner-12 infra-failure auto-re-run budget (actions: write,
# up to N re-runs of infra-signatured failures). zyclanium's lanes
# are read-only by design, so this port CLASSIFIES infra signatures
# in the failure report but stays fail-closed - a red run blocks,
# and the classification names whether the red is GitHub's fault or
# the tree's (the owner re-runs by hand when the evidence says
# infra). Classification can never turn a red into a green; it only
# sharpens the report.
#
# Semantics (the template contract):
#   - a ci.yml run for the SHA is queued/in_progress -> keep polling
#   - the newest completed run must be conclusion=success:
#       success          -> the gate passes
#       failure/other    -> classified (infra vs tree), then FAILS
#       cancelled        -> fails with a recovery hint (a cancelled
#                           CI never verified the code; the usual
#                           cause is a newer main push cancelling it
#                           via concurrency)
#   - no ci.yml run exists after the grace period -> the gate
#       PASSES: ci.yml runs on every push, so a missing run means
#       Actions never registered one at push time (there is no run
#       to wait for; the unconditional gate-keepers lane covered
#       that push)
#
# Env (provided by GitHub Actions):
#   GITHUB_API_URL, GITHUB_REPOSITORY, GITHUB_SHA, GITHUB_TOKEN
# Optional overrides:
#   WAIT_TIMEOUT_SECS    (default 1800) total polling budget
#   WAIT_GRACE_SECS      (default   90) window for a sibling
#                                    branch-push run to register
#   WAIT_POLL_SECS       (default   30) poll interval
#   WAIT_WORKFLOW_PATH   (default .github/workflows/ci.yml)
#
# Usage (from a lane carrying permissions: actions: read):
#   ./scripts/release/wait-for-ci.sh

set -euo pipefail

TIMEOUT_SECS="${WAIT_TIMEOUT_SECS:-1800}"
GRACE_SECS="${WAIT_GRACE_SECS:-90}"
POLL_SECS="${WAIT_POLL_SECS:-30}"
WORKFLOW_PATH="${WAIT_WORKFLOW_PATH:-.github/workflows/ci.yml}"
WORKFLOW_LABEL="$(basename "${WORKFLOW_PATH}")"

: "${GITHUB_API_URL:?GITHUB_API_URL is required}"
: "${GITHUB_REPOSITORY:?GITHUB_REPOSITORY is required}"
: "${GITHUB_SHA:?GITHUB_SHA is required}"
: "${GITHUB_TOKEN:?GITHUB_TOKEN is required}"

deadline=$(($(date +%s) + TIMEOUT_SECS))
grace_until=$(($(date +%s) + GRACE_SECS))

# Newest push-run of the waited workflow for the exact SHA, or "".
# Output: "run_id|status|conclusion|html_url" (conclusion "-" until
# the run completes). Filtered to event=push + branch=main so
# pull_request-triggered runs of the same SHA never satisfy or fail
# the gate.
newest_run() {
	curl -fsSL \
		-H "Authorization: Bearer ${GITHUB_TOKEN}" \
		-H "Accept: application/vnd.github+json" \
		"${GITHUB_API_URL}/repos/${GITHUB_REPOSITORY}/actions/runs?event=push&branch=main&head_sha=${GITHUB_SHA}&per_page=50" |
		jq -r '[.workflow_runs[] | select(.path == "'"${WORKFLOW_PATH}"'")]
                        | sort_by(.run_number)
                        | .[-1]
                        | if . == null then "" else "\(.id)|\(.status)|\(.conclusion // "-")|\(.html_url)" end'
}

# Infra signatures (the zyntralium template set): ERE alternation,
# matched case-insensitively against the failed jobs' logs. Every
# entry is a GitHub-side or network-side fault class, never a tree
# fault. Read-only classification - the report only.
INFRA_SIGNATURES='curl: \(7\)|curl: \(18\)|curl: \(22\)|curl: \(26\)|curl: \(28\)|curl: \(35\)|curl: \(56\)|curl: \(92\)|the requested URL returned error: 5|500 Internal Server Error|502 Bad Gateway|503 Service Unavailable|504 Gateway Timeout|failed to download|could not download|download failed for|temporary failure resolving|could not resolve host|network is unreachable|connection reset by peer|connection timed out|operation timed out|the runner has received a shutdown signal|failed to fetch|unable to fetch some archives'

# Classify a red run: does EVERY failed job carry an infra
# signature? Echoes "infra" or "tree" to stdout (evidence to
# stderr). Logs that cannot be fetched are treated as a tree fault
# (never classify what cannot be seen).
classify_failure() {
	local run_id="$1" jobs_url job_count i job_id job_name logs verdict="infra"
	jobs_url="${GITHUB_API_URL}/repos/${GITHUB_REPOSITORY}/actions/runs/${run_id}/jobs"
	job_count="$(curl -fsSL -H "Authorization: Bearer ${GITHUB_TOKEN}" "${jobs_url}" | jq '.jobs | length')"
	if [ "${job_count:-0}" -eq 0 ]; then
		echo "infra"
		return 0
	fi
	for ((i = 0; i < job_count; i++)); do
		job_id="$(curl -fsSL -H "Authorization: Bearer ${GITHUB_TOKEN}" "${jobs_url}" | jq -r ".jobs[${i}].id")"
		job_name="$(curl -fsSL -H "Authorization: Bearer ${GITHUB_TOKEN}" "${jobs_url}" | jq -r ".jobs[${i}].name")"
		if ! curl -fsSL -H "Authorization: Bearer ${GITHUB_TOKEN}" \
			"${jobs_url}/${job_id}/logs" 2>/dev/null |
			grep -iE "${INFRA_SIGNATURES}" >/dev/null; then
			echo "  no infra signature in job: ${job_name}" >&2
			verdict="tree"
		fi
	done
	echo "${verdict}"
}

echo "ci-gate: waiting for ${WORKFLOW_LABEL} push-run on ${GITHUB_SHA:0:12} (timeout ${TIMEOUT_SECS}s, grace ${GRACE_SECS}s)"

while :; do
	run="$(newest_run)"

	if [ -z "${run}" ]; then
		if [ "$(date +%s)" -ge "${grace_until}" ]; then
			echo "ci-gate: no ${WORKFLOW_LABEL} push-run registered for this SHA after the grace window - nothing to wait for, passing"
			exit 0
		fi
		echo "ci-gate: no run yet (inside the grace window) - polling"
		sleep "${POLL_SECS}"
		continue
	fi

	IFS='|' read -r run_id status conclusion url <<<"${run}"

	if [ "${status}" != "completed" ]; then
		echo "ci-gate: run ${run_id} is ${status} - polling (${url})"
		sleep "${POLL_SECS}"
		if [ "$(date +%s)" -ge "${deadline}" ]; then
			echo "ci-gate: FAIL - timeout waiting for ${WORKFLOW_LABEL} on ${GITHUB_SHA:0:12} (${url})"
			exit 1
		fi
		continue
	fi

	case "${conclusion}" in
	success)
		echo "ci-gate: ${WORKFLOW_LABEL} run ${run_id} is green - the caller may proceed"
		exit 0
		;;
	cancelled)
		echo "ci-gate: FAIL - the ${WORKFLOW_LABEL} run was cancelled; a cancelled CI never verified this code."
		echo "        the usual cause: a newer main push cancelled it via concurrency. re-run it (${url}) or re-push the tag."
		exit 1
		;;
	*)
		echo "ci-gate: FAIL - the ${WORKFLOW_LABEL} run ended ${conclusion} (${url})"
		verdict="$(classify_failure "${run_id}")"
		if [ "${verdict}" = "infra" ]; then
			echo "        classification: INFRA - every failed job carries a network/runner signature;"
			echo "        GitHub's fault, not the tree's. re-run the failed jobs (${url}) and re-run this gate."
		else
			echo "        classification: TREE - at least one failed job carries no infra signature;"
			echo "        the code the tag points at did not pass CI. fix the code, not the pipeline."
		fi
		exit 1
		;;
	esac
done
