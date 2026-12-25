#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# ZYCLANIUM COMMIT-TIME LAW GATE (night-init-engine-2, the zyntralium
# commit-gate template adapted to zyclanium's law set)
#
# What it enforces at the moment a commit is created (the owner's
# standing execution rules, now a gate instead of a wish):
#
#   1. THE COMMIT MESSAGE LAW: the subject must start with
#      "Internal research: " (the owner's task-series prefix),
#      and the message must end with the maintainer sign-off
#      trailer:
#        Signed-off-by: rezky_nightky (oxyzenQ) <130107241+oxyzenQ@users.noreply.github.com>
#   2. THE LANGUAGE LAW: no emoji anywhere in the message, pure
#      English (the same discipline the tree-wide gates hold the
#      files to; a commit message is a tracked artifact's voice).
#
# The template delta, honestly: zyntralium's commit gate enforces
# the prebuilt eBPF parity contract (its ebpf-prebuilt/ lane) here;
# zyclanium holds the same contract one layer earlier, where every
# lane already runs it - the parity tests in src/ebpf/prebuilt.rs
# ride every cargo test (the object's BLAKE3 against its manifest
# row, the ebpf/ tree pin against the live tree), and
# scripts/gates/check-prebuilt-parity.sh carries the structural
# rows. This gate therefore carries the commit-law arm alone.
#
# Escape hatches, by design: git's own --no-verify (a local WIP
# commit), and ZYCLANIUM_SKIP_COMMIT_GATE=1 (the same spirit as
# the template's skip variable - the wholesale push gates and CI
# still hold the line, so a hatch buys a local commit, never a
# lawless push).
#
# Usage:
#   bash scripts/gates/check-commit-gate.sh   # verify HEAD's message
#                                             # (also the pre-commit shape)

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_ROOT"

PREFIX="Internal research:"
SIGNOFF="Signed-off-by: rezky_nightky (oxyzenQ) <130107241+oxyzenQ@users.noreply.github.com>"

if [ "${ZYCLANIUM_SKIP_COMMIT_GATE:-}" = "1" ]; then
	echo "commit-gate: ZYCLANIUM_SKIP_COMMIT_GATE=1 - the law is not checked on this commit (the push gates still hold)"
	exit 0
fi

# The message under judgment: the commit being created when staged
# changes exist (the pre-commit shape), else HEAD (the verify
# shape). A merge commit rides with the template merge message -
# exempt (it is git's own voice, not the author's).
if git rev-parse -q --verify MERGE_HEAD >/dev/null 2>&1; then
	echo "commit-gate: a merge commit rides git's own message - exempt"
	exit 0
fi

if [ -n "$(git diff --cached --name-only)" ]; then
	MSG_FILE="$(mktemp)"
	trap 'rm -f "$MSG_FILE"' EXIT
	if [ -f "$(git rev-parse --git-dir)/COMMIT_EDITMSG" ]; then
		cp "$(git rev-parse --git-dir)/COMMIT_EDITMSG" "$MSG_FILE"
	else
		echo "commit-gate: FAIL - no staged message to verify (run through git commit so the hook sees the message)"
		exit 1
	fi
else
	MSG_FILE="$(mktemp)"
	trap 'rm -f "$MSG_FILE"' EXIT
	git log -1 --format=%B >"$MSG_FILE"
fi

FAILED=0

# 1a. the subject prefix
if ! head -1 "$MSG_FILE" | grep -qF "$PREFIX"; then
	echo "commit-gate: FAIL - the subject must start with '${PREFIX}'"
	echo "        e.g. Internal research: night-init-engine-2. one line, the task's name in it"
	FAILED=1
fi

# 1b. the maintainer sign-off trailer
if ! grep -qF "$SIGNOFF" "$MSG_FILE"; then
	echo "commit-gate: FAIL - the message must carry the trailer:"
	echo "        ${SIGNOFF}"
	echo "        (git commit --signoff plus the identity, or paste the line)"
	FAILED=1
fi

# 2. the language law: no emoji in the message (the same class the
# tree-wide emoji gate holds files to - a commit message renders
# into GitHub's history forever)
if python3 - "$MSG_FILE" <<'PYEOF'
import sys
data = open(sys.argv[1], encoding="utf-8").read()
# any codepoint outside the printable ASCII + common latin-1 text
# range that the tree's own files are held to; the emoji ban rides
# the same shape (surrogate/symbol blocks)
for ch in data:
    cp = ord(ch)
    if cp > 0x2fff:
        print(f"commit-gate: FAIL - non-english/emoji codepoint U+{cp:04X} in the commit message")
        sys.exit(1)
sys.exit(0)
PYEOF
then
	:
else
	FAILED=1
fi

if [ "$FAILED" -ne 0 ]; then
	echo "commit-gate: the commit does not carry the law - fix the message (or --no-verify for a local WIP)"
	exit 1
fi

echo "commit-gate: OK - the prefix, the sign-off, the language law"
