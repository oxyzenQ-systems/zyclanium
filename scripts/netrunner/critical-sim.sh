#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# The critical-usage simulation (the zejtron NETRUNNER shape, M0a
# edition - night-masterzen-1): prove the tool does the one thing it
# exists to do, against a canary this run creates itself, and prove
# the refusal lanes refuse with reasons. uid-adaptive:
#
#   root leg     - the live eBPF attach on the running kernel:
#                  create a canary process (a distinct comm name),
#                  attach, stream exec events, assert the canary's
#                  comm appears in the event stream, detach, assert
#                  the pins are swept
#   non-root leg - attach must refuse with the reason named; status
#                  answers the honest detached evidence; doctor
#                  renders its evidence rows
#
# The last line is the verdict: NETRUNNER-M0A: PASS|FAIL (n checks)
#
# Root determination is per-leg, not per-script: run the script once
# (it drops privileges only if started as root) or let CI's sudo step
# drive the root leg.

set -uo pipefail
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "${REPO_ROOT}"

for candidate in \
	"target/x86_64-unknown-linux-musl/pro-linux-amd64-v3-musl/zyclanium" \
	"target/x86_64-unknown-linux-musl/release/zyclanium"; do
	if [ -x "${candidate}" ]; then
		BIN="${candidate}"
		break
	fi
done
[ -n "${BIN:-}" ] || {
	echo "NETRUNNER-M0A: FAIL (0 checks) - no release-tier binary (build first)"
	exit 1
}

CHECKS=0
FAILED=0
note() { # note <PASS|FAIL> <text>
	CHECKS=$((CHECKS + 1))
	if [ "$1" = "PASS" ]; then
		echo "  [PASS] $2"
	else
		echo "  [FAIL] $2"
		FAILED=$((FAILED + 1))
	fi
}

echo "netrunner: binary ${BIN}, kernel $(uname -r), uid $(id -u)"
echo "--- the doctor's evidence rows (the verdict rests on them) ---"
"${BIN}" doctor 2>&1 || true
echo "--- end doctor evidence ---"

# ── the universal legs (every uid) ────────────────────────────────────
V=$("${BIN}" -V)
echo "${V}" | grep -q "zyclanium" &&
	note PASS "-V names the tool" || note FAIL "-V names the tool"
drc=0; "${BIN}" doctor >/dev/null 2>&1 || drc=$?
{ [ "${drc}" -eq 0 ] || [ "${drc}" -eq 1 ]; } &&
	note PASS "doctor answers with its verdict (exit ${drc})" ||
	note FAIL "doctor answers with its verdict (exit ${drc})"
doctor_out=$("${BIN}" doctor 2>/dev/null)
echo "${doctor_out}" | grep -qi "5\.15\|floor" &&
	note PASS "doctor names the kernel floor" || note FAIL "doctor names the kernel floor"
"${BIN}" status >/dev/null 2>&1 &&
	note PASS "status answers exit 0 (detached evidence)" ||
	note FAIL "status answers exit 0 (detached evidence)"

# ── the attach legs (uid-adaptive) ────────────────────────────────────
if [ "$(id -u)" -eq 0 ]; then
	# root leg: the live attach + canary exec event proof.
	CANARY_COMM="znrcanary$$"
	cp "${BIN}" "/tmp/${CANARY_COMM}" 2>/dev/null || CANARY_COMM=""
	if [ -n "${CANARY_COMM}" ]; then
		pin_dir=/sys/fs/bpf/zyclanium
		sudo -n true 2>/dev/null && SUDO="sudo" || SUDO=""
		attach_out=$("${SUDO}" "${BIN}" attach 2>&1); attach_rc=$?
		if [ "${attach_rc}" -eq 0 ]; then
			note PASS "attach pins the oqs_zadc (root)"
		else
			note FAIL "attach pins the oqs_zadc (root) - exit ${attach_rc}; the attach evidence:"
			echo "${attach_out}" | head -4 | sed 's/^/         /'
		fi
		if [ -d "${pin_dir}" ] && [ -n "$(ls "${pin_dir}" 2>/dev/null)" ]; then
			note PASS "pins exist under /sys/fs/bpf/zyclanium"
			# The lifecycle stream rides the -v default run (the exec
			# lines follow each 1s tick of the piped table; there is
			# no `run` command - the old reader here was one, so the
			# stream was never read). A bounded 8s reader with a 1s
			# head start and a 3s tail brackets the canary's two
			# execs with drain points. The reader is backgrounded, not
			# wrapped in a subshell: a note counted inside a subshell
			# is a note the arbitration never sees (the row FAILed
			# while the verdict read PASS - the defect this closes).
			timeout 8 "${BIN}" -v >/tmp/nr-events.$$ 2>&1 &
			RUN_PID=$!
			sleep 1
			"/tmp/${CANARY_COMM}" -V >/dev/null 2>&1
			"/tmp/${CANARY_COMM}" -V >/dev/null 2>&1
			sleep 3
			kill "${RUN_PID}" 2>/dev/null
			wait "${RUN_PID}" 2>/dev/null
			if grep -q "${CANARY_COMM}" /tmp/nr-events.$$; then
				note PASS "the canary's exec appears in the event stream"
			else
				note FAIL "the canary's exec missing from the event stream: $(head -3 /tmp/nr-events.$$ 2>/dev/null | tr '\n' ';')"
			fi
			rm -f /tmp/nr-events.$$
			"${SUDO}" "${BIN}" detach >/dev/null 2>&1
			[ -d "${pin_dir}" ] && [ -n "$(ls "${pin_dir}" 2>/dev/null)" ] &&
				note FAIL "detach swept the pins" || note PASS "detach swept the pins"
		else
			note FAIL "pins exist under /sys/fs/bpf/zyclanium (attach failed above is the cause)"
		fi
		rm -f "/tmp/${CANARY_COMM}"
	else
		note FAIL "canary binary copy for the exec proof"
	fi
else
	# non-root leg: the refusal direction, with the reason named.
	out=$("${BIN}" attach 2>&1); rc=$?
	[ "${rc}" -ne 0 ] &&
		note PASS "attach refuses non-root (exit ${rc})" ||
		note FAIL "attach refuses non-root (exit ${rc})"
	echo "${out}" | grep -qi "root\|refus\|capabil" &&
		note PASS "the refusal names its reason" || note FAIL "the refusal names its reason"
	echo "netrunner: non-root leg only (the root leg needs the CI sudo step)"
fi

echo "NETRUNNER-M0A: PASS|FAIL arbitration: $([ ${FAILED} -eq 0 ] && echo PASS || echo FAIL) (${CHECKS} checks)"
if [ ${FAILED} -eq 0 ]; then
	echo "NETRUNNER-M0A: PASS (${CHECKS} checks)"
	exit 0
fi
echo "NETRUNNER-M0A: FAIL (${FAILED} of ${CHECKS} checks)"
exit 1
