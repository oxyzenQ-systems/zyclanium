#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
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
#      and the message must carry the maintainer sign-off trailer:
#        Signed-off-by: rezky_nightky (oxyzenQ) <130107241+oxyzenQ@users.noreply.github.com>
#   2. THE LANGUAGE LAW: no emoji anywhere in the message, pure
#      English (the same discipline the tree-wide gates hold the
#      files to; a commit message is a tracked artifact's voice).
#
# THE HOOK IS `commit-msg`, NOT `pre-commit` (night-focus-6, found by
# experiment): git runs pre-commit BEFORE the message of a `-m`/`-F`
# commit exists - COMMIT_EDITMSG is written only after that hook
# passes. As a pre-commit gate this script refused EVERY commit in a
# fresh clone ("no staged message to verify") and, wherever a stale
# COMMIT_EDITMSG lingered from an older commit, judged THAT message
# instead of the one being written. The commit-msg hook receives the
# real message file as its argument, which is the only point where
# the message under judgment is the message being created.
#
# The template delta, honestly: zyntralium's commit gate enforces
# the prebuilt eBPF parity contract (its ebpf-prebuilt/ lane) here;
# zyclanium holds the same contract one layer earlier, where every
# lane already runs it - the parity tests in src/ebpf/prebuilt.rs
# ride every cargo test (the object's BLAKE3 against its manifest
# row, the ebpf/ tree pin against the live tree), and
# scripts/gates/check-prebuilt-parity.sh carries the structural
# rows. This gate therefore carries the message-law arm alone; the
# hook runs the attribution law beside it
# (scripts/gates/check-commit-trailers.sh, its own fixture matrix).
#
# Escape hatches, by design: git's own --no-verify (a local WIP
# commit), and ZYCLANIUM_SKIP_COMMIT_GATE=1 (the same spirit as
# the template's skip variable - the wholesale push gates and CI
# still hold the line, so a hatch buys a local commit, never a
# lawless push).
#
# Usage:
#   check-commit-gate.sh <message-file>   # the commit-msg hook shape:
#                                         # judge the file git hands over
#   check-commit-gate.sh                 # verify HEAD's message
#   check-commit-gate.sh --self-test     # the verdict matrix + the live
#                                         # hook rehearsals in a throwaway
#                                         # repository (both hook gates)

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_ROOT"

PREFIX="Internal research:"
SIGNOFF="Signed-off-by: rezky_nightky (oxyzenQ) <130107241+oxyzenQ@users.noreply.github.com>"

# judge <message-file>: prints the failures, exits 0 only when the
# message carries the whole law. Pure over the file - the hook, the
# verify shape and the self-test all walk this one function.
judge() {
	local msg="$1"
	local failed=0
	if ! head -1 "${msg}" | grep -qF "${PREFIX}"; then
		echo "commit-gate: FAIL - the subject must start with '${PREFIX}'"
		echo "        e.g. Internal research: night-init-engine-2. one line, the task's name in it"
		failed=1
	fi
	if ! grep -qF "${SIGNOFF}" "${msg}"; then
		echo "commit-gate: FAIL - the message must carry the trailer:"
		echo "        ${SIGNOFF}"
		echo "        (git commit --signoff plus the identity, or paste the line)"
		failed=1
	fi
	# the language law: a commit message is held to a stricter
	# class than the files - the symbol and dingbat blocks from
	# U+2600 up (which is where the emoji live, the check-mark and
	# the star included) and the arrow block. The tree-wide emoji
	# gate (scripts/gates/check-emoji.sh) blocks the emoji classes
	# and lets the typographic house style ride, prose arrows
	# included; a commit message renders into the history forever,
	# in plain text, so it takes neither. The old threshold sat at
	# U+3000 and waved a check-mark emoji through.
	if ! python3 - "${msg}" <<'PYEOF'
import sys
data = open(sys.argv[1], encoding="utf-8").read()
for ch in data:
    cp = ord(ch)
    if cp >= 0x2600 or 0x2190 <= cp <= 0x21FF:
        print(f"commit-gate: FAIL - non-english/emoji codepoint U+{cp:04X} in the commit message")
        sys.exit(1)
sys.exit(0)
PYEOF
	then
		failed=1
	fi
	[ "${failed}" -eq 0 ]
}

# ── self-test mode ─────────────────────────────────────────────────
self_test() {
	local pass=0 fail=0
	# the scratch dir is script-global: the EXIT trap fires after this
	# function returned, where a `local` would be out of scope
	SELFTEST_TMP="$(mktemp -d)"
	local tmp="${SELFTEST_TMP}"
	trap 'rm -rf "${SELFTEST_TMP:-}"' EXIT
	GATE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/$(basename "${BASH_SOURCE[0]}")"

	# 1. the verdict matrix over message files
	t() { # t <expect:ok|refused> <name> <message>
		local msg="${tmp}/msg.txt"
		printf '%b' "$3" >"${msg}"
		if judge "${msg}" >/dev/null 2>&1; then got=ok; else got=refused; fi
		if [ "${got}" = "$1" ]; then
			echo "  [PASS] $2"
			pass=$((pass + 1))
		else
			echo "  [FAIL] $2 (expected $1, got ${got})"
			fail=$((fail + 1))
		fi
	}
	LAWFUL="Internal research: night-selftest. one line\n\nSigned-off-by: rezky_nightky (oxyzenQ) <130107241+oxyzenQ@users.noreply.github.com>\n"
	t ok "lawful message" "${LAWFUL}"
	t refused "missing prefix" "night-selftest. no prefix\n\nSigned-off-by: rezky_nightky (oxyzenQ) <130107241+oxyzenQ@users.noreply.github.com>\n"
	t refused "missing sign-off" "Internal research: night-selftest. no trailer\n"
	t refused "prefix in the body only" "release: subject\n\nInternal research: in the body\nSigned-off-by: rezky_nightky (oxyzenQ) <130107241+oxyzenQ@users.noreply.github.com>\n"
	t refused "check-mark emoji (U+2705, the codepoint the old threshold missed)" "Internal research: night-selftest. \xe2\x9c\x85\nSigned-off-by: rezky_nightky (oxyzenQ) <130107241+oxyzenQ@users.noreply.github.com>\n"
	t refused "smiley emoji (U+1F600)" "Internal research: night-selftest. \xf0\x9f\x98\x80\nSigned-off-by: rezky_nightky (oxyzenQ) <130107241+oxyzenQ@users.noreply.github.com>\n"
	t refused "arrow codepoint (U+2192)" "Internal research: night-selftest. \xe2\x86\x92\nSigned-off-by: rezky_nightky (oxyzenQ) <130107241+oxyzenQ@users.noreply.github.com>\n"
	t ok "em dash in the body (U+2014, the family's punctuation)" "Internal research: night-selftest. the verdict \xe2\x80\x94 named\nSigned-off-by: rezky_nightky (oxyzenQ) <130107241+oxyzenQ@users.noreply.github.com>\n"

	# 2. the live hook rehearsal - the exact fresh-repository shape
	#    that exposed the pre-commit defect: no COMMIT_EDITMSG has
	#    ever existed here, and the first commit must pass when it
	#    is lawful and refuse when it is not.
	local repo="${tmp}/repo"
	git init -q "${repo}"
	git -C "${repo}" config user.name "rezky_nightky (oxyzenQ)"
	git -C "${repo}" config user.email "130107241+oxyzenQ@users.noreply.github.com"
	git -C "${repo}" config --local commit.gpgsign false
	mkdir -p "${repo}/scripts/gates" "${repo}/.githooks"
	cp "${GATE}" "${repo}/scripts/gates/check-commit-gate.sh"
	cp "${REPO_ROOT}/scripts/gates/check-commit-trailers.sh" "${repo}/scripts/gates/check-commit-trailers.sh"
	cp "${REPO_ROOT}/.githooks/commit-msg" "${repo}/.githooks/commit-msg"
	chmod 755 "${repo}/.githooks/commit-msg"
	git -C "${repo}" config core.hooksPath .githooks
	echo x >"${repo}/a.txt"
	git -C "${repo}" add a.txt
	if git -C "${repo}" commit -q -m "lawless first commit" 2>/dev/null; then
		echo "  [FAIL] the lawless first commit was accepted"
		fail=$((fail + 1))
	else
		echo "  [PASS] the lawless first commit is refused"
		pass=$((pass + 1))
	fi
	if git -C "${repo}" rev-parse -q --verify HEAD >/dev/null 2>&1; then
		echo "  [FAIL] a refused commit left a HEAD behind"
		fail=$((fail + 1))
	else
		echo "  [PASS] the refusal created no commit"
		pass=$((pass + 1))
	fi
	if git -C "${repo}" commit -q -m "Internal research: night-selftest. the lawful first commit" -m "Signed-off-by: rezky_nightky (oxyzenQ) <130107241+oxyzenQ@users.noreply.github.com>" 2>/dev/null; then
		echo "  [PASS] the lawful first commit in a fresh repository is accepted"
		pass=$((pass + 1))
	else
		echo "  [FAIL] the lawful first commit was refused"
		fail=$((fail + 1))
	fi
	# the second gate of the hook: the lawful shape carrying a tool
	# vendor's attribution line is refused, and nothing is created
	# (the hook's own output names the trailer)
	if git -C "${repo}" commit -q --allow-empty -m "Internal research: night-selftest. planted vendor trailer" -m "Signed-off-by: rezky_nightky (oxyzenQ) <130107241+oxyzenQ@users.noreply.github.com>" -m "Co-Authored-By: Z CLI <noreply@z.ai>" 2>/dev/null; then
		echo "  [FAIL] a commit carrying a vendor attribution trailer was accepted"
		fail=$((fail + 1))
	else
		echo "  [PASS] a commit carrying a vendor attribution trailer is refused"
		pass=$((pass + 1))
	fi
	if git -C "${repo}" log --format=%B | grep -qF "Co-Authored-By: Z CLI"; then
		echo "  [FAIL] a refused vendor trailer left a commit behind"
		fail=$((fail + 1))
	else
		echo "  [PASS] the refused trailer left no commit behind"
		pass=$((pass + 1))
	fi
	# the owner's own agent rides as co-author: accepted (the owner's
	# oQs- agent is the one lawful co-author line)
	if git -C "${repo}" commit -q --allow-empty -m "Internal research: night-selftest. the owner's own agent co-authors" -m "Signed-off-by: rezky_nightky (oxyzenQ) <130107241+oxyzenQ@users.noreply.github.com>" -m "Co-Authored-By: oQs-7.1-cosmic (796T-p custom neuralzen) <noreply@oxyzenQ-systems.private>" 2>/dev/null; then
		echo "  [PASS] the owner's own agent co-author line is accepted"
		pass=$((pass + 1))
	else
		echo "  [FAIL] the owner's own agent co-author line was refused"
		fail=$((fail + 1))
	fi
	# the stale-message arm: an amend that drops the law must be
	# refused by the NEW message, not waved through by the old one
	if git -C "${repo}" commit -q --amend -m "amended without the law" 2>/dev/null; then
		echo "  [FAIL] a lawless amend was accepted"
		fail=$((fail + 1))
	else
		echo "  [PASS] a lawless amend is refused (the message under judgment is the new one)"
		pass=$((pass + 1))
	fi
	# 3. the verify shape over HEAD, run inside the throwaway repo
	if git -C "${repo}" rev-parse -q --verify HEAD >/dev/null 2>&1 &&
		(cd "${repo}" && bash scripts/gates/check-commit-gate.sh >/dev/null 2>&1); then
		echo "  [PASS] the verify shape answers ok over a lawful HEAD"
		pass=$((pass + 1))
	else
		echo "  [FAIL] the verify shape did not answer ok over a lawful HEAD"
		fail=$((fail + 1))
	fi

	echo "commit-gate self-test: ${pass} passed, ${fail} failed (8 verdict cases + 7 live hook rehearsals)"
	[ "${fail}" -eq 0 ]
}

case "${1:-}" in
	--self-test)
		if [ "${ZYCLANIUM_SKIP_COMMIT_GATE:-}" = "1" ]; then
			echo "commit-gate: ZYCLANIUM_SKIP_COMMIT_GATE=1 is set - unset it to run the self-test"
			exit 1
		fi
		self_test
		exit $?
	;;
	-h | --help)
		sed -n '/^# Usage:/,/^$/p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
		exit 0
	;;
esac

if [ "${ZYCLANIUM_SKIP_COMMIT_GATE:-}" = "1" ]; then
	echo "commit-gate: ZYCLANIUM_SKIP_COMMIT_GATE=1 - the law is not checked on this commit (the push gates still hold)"
	exit 0
fi

# The message under judgment: the file git hands the commit-msg hook
# ($1), or HEAD's message when no file is named (the verify shape). A
# merge commit rides with the template merge message - exempt (it is
# git's own voice, not the author's).
if git rev-parse -q --verify MERGE_HEAD >/dev/null 2>&1; then
	echo "commit-gate: a merge commit rides git's own message - exempt"
	exit 0
fi

MSG_FILE="$(mktemp)"
trap 'rm -f "${MSG_FILE}"' EXIT
if [ -n "${1:-}" ]; then
	MSG_FILE="$1"
	trap - EXIT
else
	git log -1 --format=%B >"${MSG_FILE}"
fi

if judge "${MSG_FILE}"; then
	echo "commit-gate: OK - the prefix, the sign-off, the language law"
else
	echo "commit-gate: the commit does not carry the law - fix the message (or --no-verify for a local WIP)"
	exit 1
fi
