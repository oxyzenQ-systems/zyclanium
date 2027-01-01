#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# ZYCLANIUM COMMIT TRAILER GATE
#
# The commit-msg arm of the attribution contract: a tool vendor's
# attribution line never rides a commit. The owner's rule: an AI the
# owner built may co-author; a third-party vendor's AI may not.
#
# What is tested - two seats, one verdict:
#   - every trailer git parses out of the message
#     (git interpret-trailers --parse - git's own parser, so key case
#     never matters and folded values arrive joined);
#   - every line of the message, wherever it sits. An
#     attribution-shaped line (Signed-off-by:, Co-Authored-By:,
#     Reviewed-by:, ...) gets both rules: a line git does not parse
#     as a trailer still rides the commit, so a vendor line buried
#     above the trailer block fails exactly like one that sits inside
#     it. Any other line gets the address rule alone, so a vendor
#     address in angle brackets never appears in a commit message at
#     all, while prose that names a vendor agent without an address
#     stays legal.
#
# A trailer fails when it names a vendor:
#   - by its domain inside <...> ("<x@z.ai>", "<x@mail.z.ai>"). The
#     match must be the tail of the address and is anchored by "@" or
#     "." in front and ">" behind, so a URL trailer
#     (See-Also: https://z.ai/...) is never an identity and a
#     look-alike domain ("notz.ai", "z.ai.evil.example") cannot match.
#     A vendor domain fails unconditionally: the owner holds no
#     address at a vendor domain, so no name shields it.
#   - by its agent name at the head of the value ("Z CLI <...>",
#     "Copilot (...) <...>"), ending on a word boundary, so look-alikes
#     (Z CLIne, Claudette) pass. The owner's own identities lead with
#     an owner name (the oQs- agent family, the owner's handles), so
#     an owner token is anchored at the head of the value and never
#     shields a vendor name: "Z CLI <noreply@z.ai> (oxyzenQ)" fails.
#
# Seats (one implementation, every place a commit could slip through):
#   - commit time: .githooks/commit-msg (core.hooksPath=.githooks,
#     wired by gate-keepers.sh's self-install and by scripts/setup.sh)
#     runs this gate on the message file git hands it, right after
#     the message-law gate (check-commit-gate.sh);
#   - wholesale time: gate-keepers.sh runs --self-test and --check,
#     and the CI gate-keepers lane hands it the push range, so every
#     commit of a push is seen, not only its tip;
#   - --no-verify is git's own contract, not a hole here: the
#     wholesale run still sees the commit before anything ships.
#
# Usage:
#   bash scripts/gates/check-commit-trailers.sh <message-file>          # hook mode
#   bash scripts/gates/check-commit-trailers.sh --check [<range>]       # scan commits (default: HEAD)
#   bash scripts/gates/check-commit-trailers.sh --self-test             # fixture matrix
set -euo pipefail

# The denylist. Vendor identity domains: each entry is a regex
# fragment matched ONLY as the tail of an address inside <...>.
VENDOR_DOMAINS=(
	'z\.ai'
	'anthropic\.com'
	'claude\.ai'
	'openai\.com'
	'x\.ai'
	'mistral\.ai'
	'cohere\.com'
	'deepmind\.com'
	'perplexity\.ai'
	'cursor\.com'
	'codeium\.com'
	'cline\.bot'
	'devin\.ai'
)

# Vendor agent names that ride a SHARED domain (a github.com noreply
# address) or no address at all, where a domain rule cannot see them.
# Each entry is a regex fragment matched at the START of the trailer
# value; the gate adds the word boundary after it.
VENDOR_NAMES=(
	'Z[ ._-]?CLI'
	'Z[.]?ai[ ._-]?CLI'
	'Copilot'
	'GitHub Copilot'
	'Gemini'
	'Gemini CLI'
	'ChatGPT'
	'Codex'
	'OpenAI Codex'
	'Claude'
	'Claude Code'
	'Grok'
	'Cursor'
	'Windsurf'
	'Cline'
	'Roo Code'
	'Devin'
	'Amazon Q'
)

# The owner's names: an owner identity LEADS with one of these. Each
# entry is a regex fragment anchored at the start of the value by the
# gate. The oQs- prefix is the owner's own agent family (oQs-BW1,
# oQs-7.1-cosmic, ...) and matches as a prefix; the handles end on a
# word boundary. Anchored on purpose: an owner token anywhere else in
# the value never shields a vendor identity.
OWNER_NAMES=(
	'oQs-'
	'rezky_nightky([^A-Za-z0-9_]|$)'
	'oxyzenQ([^A-Za-z0-9_]|$)'
)

# Attribution keys: the trailer keys that name who wrote the commit.
# A line starting with one of these, anywhere in the message, is an
# attribution line and is tested even where git parses no trailer.
ATTRIBUTION_KEY='^(signed-off-by|co-authored-by|co-developed-by|acked-by|reviewed-by|tested-by|reported-by|suggested-by|helped-by|mentored-by|written-by|authored-by|author)[[:space:]]*:'

# The test.
matched=""

is_vendor_domain() {
	local fragment
	for fragment in "${VENDOR_DOMAINS[@]}"; do
		if grep -qiE "<[^>]*[.@]${fragment}[[:space:]]*>" <<<"$1"; then
			matched="${fragment//\\/}"
			return 0
		fi
	done
	return 1
}

is_vendor_name() {
	local fragment
	for fragment in "${VENDOR_NAMES[@]}"; do
		if grep -qiE "^${fragment}([^A-Za-z0-9]|$)" <<<"$1"; then
			matched="${fragment//\\/}"
			return 0
		fi
	done
	return 1
}

leads_with_owner_name() {
	local fragment
	for fragment in "${OWNER_NAMES[@]}"; do
		if grep -qiE "^${fragment}" <<<"$1"; then
			return 0
		fi
	done
	return 1
}

# test_trailer <key> <value> [domain-only]: prints one line per
# offending trailer. The third argument limits the test to the vendor
# address rule, for lines that are not attribution lines. The seen map
# keeps a trailer that sits in the parsed block from being reported
# twice (parsed seat and line seat both reach it).
declare -A seen=()
test_trailer() {
	local key="$1" value="$2" domain_only="${3:-}" rule=""

	[ -n "${seen["${key}|${value}"]:-}" ] && return 0
	seen["${key}|${value}"]=1

	if is_vendor_domain "$value"; then
		rule="vendor domain (${matched})"
	elif [ -z "$domain_only" ] && is_vendor_name "$value" && ! leads_with_owner_name "$value"; then
		rule="vendor agent name (${matched})"
	fi

	if [ -n "$rule" ]; then
		printf '    %s: %s  <- %s\n' "$key" "$value" "$rule"
		return 1
	fi
	return 0
}

# scan_message <message-file>: prints every offending trailer and
# returns the number of findings as the exit status.
scan_message() {
	local message_file="$1"
	local findings=0 trailer key value line got

	seen=()
	while IFS= read -r trailer; do
		[ -n "$trailer" ] || continue
		key="${trailer%%:*}"
		value="${trailer#*:}"
		value="${value# }"
		got=0
		test_trailer "$key" "$value" || got=$?
		findings=$((findings + got))
	done < <(git interpret-trailers --parse <"$message_file")

	# Every line of the message: an attribution line gets both
	# rules, any other line the address rule alone, so a vendor
	# address in angle brackets never appears anywhere in a commit
	# message, while prose that names a vendor agent without an
	# address stays legal.
	while IFS= read -r line || [ -n "$line" ]; do
		if grep -qiE "${ATTRIBUTION_KEY}" <<<"$line"; then
			key="${line%%:*}"
			value="${line#*:}"
			value="${value# }"
			got=0
			test_trailer "$key" "$value" || got=$?
		else
			got=0
			test_trailer "(line)" "$line" domain-only || got=$?
		fi
		findings=$((findings + got))
	done <"$message_file"

	return "$findings"
}

report() {
	local scope="$1"
	local message_file="$2"
	local findings=0

	scan_message "$message_file" || findings=$?

	if [ "$findings" -gt 0 ]; then
		echo "FAIL: commit trailer gate - ${findings} vendor attribution trailer(s) on ${scope}"
		echo "      a tool vendor's attribution line never rides a commit; strip the"
		echo "      trailer(s) above (the owner's own oQs- agent and human co-authors pass)"
		return 1
	fi
	echo "OK: commit trailer gate - no vendor attribution trailer on ${scope}"
}

# check_commits [<range>]: scan every commit of the range (default
# HEAD - the tip only). Each offending commit is named by hash and
# subject ahead of its trailers, so a line buried under later commits
# is pointed at, not merely counted.
check_commits() {
	local range="${1:-HEAD}"
	local commit total=0 bad=0 tmp findings

	if ! git rev-list "$range" >/dev/null 2>&1; then
		echo "ERROR: not a commit range git can list: ${range}" >&2
		exit 2
	fi
	tmp="$(mktemp)"

	for commit in $(git rev-list --reverse "$range"); do
		total=$((total + 1))
		git log -1 --format=%B "$commit" >"$tmp"
		findings=0
		scan_message "$tmp" | sed "s/^/      /" || findings="${PIPESTATUS[0]}"
		if [ "$findings" -gt 0 ]; then
			bad=$((bad + 1))
			echo "      ^ ${commit} $(git log -1 --format=%s "$commit")"
		fi
	done
	rm -f "$tmp"

	if [ "$bad" -gt 0 ]; then
		echo "FAIL: commit trailer gate - ${bad} of ${total} commit(s) in ${range} carry a vendor attribution trailer"
		echo "      a tool vendor's attribution line never rides a commit; strip the"
		echo "      trailer(s) above (the owner's own oQs- agent and human co-authors pass)"
		return 1
	fi
	echo "OK: commit trailer gate - no vendor attribution trailer on ${total} commit(s) in ${range}"
}

# The self-test (the fixture matrix). Every fixture is a full commit
# message; expected is 0 (pass) or non-zero (reject). The matrix covers
# the owner shape, every rule, every anchoring claim, the look-alikes,
# the attribution line outside the trailer block, and the range scan
# over a buried commit.
self_test() {
	local tmp
	tmp="$(mktemp -d)"
	trap 'rm -rf "$tmp"' RETURN

	local owner_sob='Signed-off-by: rezky_nightky (oxyzenQ) <130107241+oxyzenQ@users.noreply.github.com>'
	local owner_agent='Co-Authored-By: oQs-7.1-cosmic (796T-p custom neuralzen) <noreply@oxyzenQ-systems.private>'

	local -a names expect bodies
	local n=0

	add() {
		names+=("$1")
		expect+=("$2")
		bodies+=("$3")
		n=$((n + 1))
	}

	add "owner shape (sign-off + own agent)" 0 \
		"Internal research: night-x. do the thing

${owner_sob}
${owner_agent}"

	add "owner shape (sign-off only)" 0 \
		"Internal research: night-x. do the thing

${owner_sob}"

	add "owner bot and agent names lead with the owner token" 0 \
		"Internal research: night-x. do the thing

${owner_sob}
Co-Authored-By: oQs-BW1 (oxyzenQ-systems Bot Work 1) <noreply@oxyzenQ-systems.private>
Co-Authored-By: oxyzenQ-systems CI <ci@oxyzenQ-systems.private>"

	add "planted vendor trailer (Z CLI)" 1 \
		"Internal research: night-x. do the thing

${owner_sob}
Co-Authored-By: Z CLI <noreply@z.ai>"

	add "vendor address under a human-looking name" 1 \
		"Internal research: night-x. do the thing

Co-Authored-By: Alice <noreply@anthropic.com>"

	add "vendor subdomain" 1 \
		"Internal research: night-x. do the thing

Co-Authored-By: Bob <bob@mail.z.ai>"

	add "vendor named in prose only" 0 \
		"Internal research: night-x. do the thing

The first draft came out of Z CLI and was reworked by hand;
no vendor identity rides the trailer block.

${owner_sob}"

	add "human co-author" 0 \
		"Internal research: night-x. do the thing

${owner_sob}
Co-Authored-By: Jane Doe <jane@example.com>"

	add "look-alike names and domains" 0 \
		"Internal research: night-x. do the thing

${owner_sob}
Co-Authored-By: Z CLIne <zcline@example.com>
Co-Authored-By: Claudette <claudette@example.com>
Co-Authored-By: Copilotte <c@example.com>
Co-Authored-By: Mallory <x@notz.ai>
Co-Authored-By: Mallory <x@z.ai.evil.example>"

	add "lowercase key, vendor domain (Codex)" 1 \
		"Internal research: night-x. do the thing

Co-authored-by: OpenAI Codex <codex@openai.com>
${owner_sob}"

	add "vendor riding the sign-off slot" 1 \
		"Internal research: night-x. do the thing

Signed-off-by: Z CLI <noreply@z.ai>
${owner_agent}"

	add "URL trailer on a vendor host (not an identity)" 0 \
		"Internal research: night-x. do the thing

See-Also: https://z.ai/some/doc
${owner_sob}"

	add "agent name on a shared domain (Copilot)" 1 \
		"Internal research: night-x. do the thing

${owner_sob}
Co-authored-by: GitHub Copilot <198982749+Copilot@users.noreply.github.com>"

	add "owner token never shields a vendor domain" 1 \
		"Internal research: night-x. do the thing

${owner_sob}
Co-Authored-By: Z CLI <noreply@z.ai> (oxyzenQ)
Co-Authored-By: Z CLI oQs- <noreply@z.ai>
Co-Authored-By: Z CLI <oxyzenQ@z.ai>"

	add "owner token never shields a vendor name on a shared domain" 1 \
		"Internal research: night-x. do the thing

${owner_sob}
Co-Authored-By: Copilot (oxyzenQ) <198982749+Copilot@users.noreply.github.com>"

	add "vendor agent without an address" 1 \
		"Internal research: night-x. do the thing

${owner_sob}
Co-Authored-By: Claude Code"

	add "attribution line above the trailer block" 1 \
		"Internal research: night-x. do the thing

Co-Authored-By: Z CLI <noreply@z.ai>

${owner_sob}
${owner_agent}"

	add "attribution line in the leading block" 1 \
		"Internal research: night-x. do the thing

Co-Authored-By: Z CLI <noreply@z.ai>
${owner_sob}

Body paragraph."

	add "attribution line under another key" 1 \
		"Internal research: night-x. do the thing

${owner_sob}
Reviewed-by: Z CLI <noreply@z.ai>"

	add "non-attribution key naming the vendor in prose" 0 \
		"Internal research: night-x. do the thing

Note: the first draft came out of Z CLI and was reworked by hand.
${owner_sob}"

	add "vendor address mid-line in prose" 1 \
		"Internal research: night-x. do the thing

Before the fix the trailer Co-Authored-By: Z CLI <noreply@z.ai>
was accepted by the gate; this commit message shows the shape.
${owner_sob}"

	add "vendor host in a prose URL (not an address)" 0 \
		"Internal research: night-x. do the thing

Docs: the vendor's side is published at https://z.ai/docs and
names no co-author.
${owner_sob}"

	local passed=0 failed=0 i file got
	for i in "${!names[@]}"; do
		file="${tmp}/msg-${i}.txt"
		printf '%s\n' "${bodies[$i]}" >"$file"
		got=0
		scan_message "$file" >/dev/null || got=$?
		if { [ "${expect[$i]}" -eq 0 ] && [ "$got" -eq 0 ]; } ||
			{ [ "${expect[$i]}" -ne 0 ] && [ "$got" -ne 0 ]; }; then
			passed=$((passed + 1))
			echo "  PASS  ${names[$i]}"
		else
			failed=$((failed + 1))
			echo "  FAIL  ${names[$i]} (expected $([ "${expect[$i]}" -eq 0 ] && echo pass || echo reject), got $([ "$got" -eq 0 ] && echo pass || echo reject))"
		fi
	done

	# The range seat: a clean tip over a buried vendor commit. The
	# bare --check sees the tip and passes; the range names the
	# buried commit.
	local range_repo="${tmp}/range"
	git init -q "$range_repo"
	git -C "$range_repo" config user.name "fixture"
	git -C "$range_repo" config user.email "fixture@example.invalid"
	git -C "$range_repo" config commit.gpgsign false
	echo base >"$range_repo/file"
	git -C "$range_repo" add file
	git -C "$range_repo" commit -q -m "base

${owner_sob}"
	local base
	base="$(git -C "$range_repo" rev-parse HEAD)"
	echo buried >>"$range_repo/file"
	git -C "$range_repo" add file
	git -C "$range_repo" commit -q -m "buried

${owner_sob}
Co-Authored-By: Z CLI <noreply@z.ai>"
	local buried
	buried="$(git -C "$range_repo" rev-parse HEAD)"
	echo tip >>"$range_repo/file"
	git -C "$range_repo" add file
	git -C "$range_repo" commit -q -m "tip

${owner_sob}
${owner_agent}"
	local tip
	tip="$(git -C "$range_repo" rev-parse HEAD)"

	got=0
	(cd "$range_repo" && check_commits "${base}..${tip}" >"$tmp/range.txt") || got=$?
	if [ "$got" -ne 0 ] && grep -q "^      \^ ${buried} buried" "$tmp/range.txt"; then
		passed=$((passed + 1))
		echo "  PASS  range scan names the buried commit"
	else
		failed=$((failed + 1))
		echo "  FAIL  range scan names the buried commit"
	fi
	got=0
	(cd "$range_repo" && check_commits "${buried}..${tip}" >/dev/null) || got=$?
	if [ "$got" -eq 0 ]; then
		passed=$((passed + 1))
		echo "  PASS  range scan passes a clean range"
	else
		failed=$((failed + 1))
		echo "  FAIL  range scan passes a clean range"
	fi
	got=0
	(cd "$range_repo" && check_commits "${tip}..${tip}" >/dev/null) || got=$?
	if [ "$got" -eq 0 ]; then
		passed=$((passed + 1))
		echo "  PASS  range scan tolerates an empty range"
	else
		failed=$((failed + 1))
		echo "  FAIL  range scan tolerates an empty range"
	fi

	echo "commit trailer gate fixture matrix: ${passed} passed, ${failed} failed"
	[ "$failed" -eq 0 ]
}

# The entry.
case "${1:-}" in
--self-test)
	self_test
	;;
--check)
	if ! git rev-parse --verify HEAD >/dev/null 2>&1; then
		echo "OK: commit trailer gate - no HEAD on this branch yet"
		exit 0
	fi
	if [ "$#" -ge 2 ]; then
		check_commits "$2"
	else
		tmp="$(mktemp)"
		trap 'rm -f "$tmp"' EXIT
		git log -1 --format='%B' HEAD >"$tmp"
		report "HEAD" "$tmp"
	fi
	;;
--help | -h)
	sed -n '/^# Usage:/,/^set -euo/p' "$0" | sed '$d' | sed 's/^# \{0,1\}//'
	;;
-* | "")
	echo "ERROR: expected a commit-message file, --check [<range>], or --self-test (got: '${1:-}')" >&2
	exit 2
	;;
*)
	if [ ! -r "$1" ]; then
		echo "ERROR: cannot read message file: $1" >&2
		exit 2
	fi
	report "the message" "$1"
	;;
esac
