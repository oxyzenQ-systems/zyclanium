#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# THE WITNESS BATTERY (night-masterzen-2, the kernel-witness payload):
# the FULL M0a surface suite against the packed binary, root, on the
# booted kernel - the same surface list the rootless harness runs,
# but here the attach lifecycle runs LIVE (a real tracepoint program
# planted on THIS kernel, real events streamed from it, the pins
# swept clean after). This is the proof the owner asked CI to carry:
# not "the code compiles", but "the tap plants and streams on the
# booted kernel".
#
# Runs INSIDE the micro-VM from /opt/zyclanium (PID 1 relays this
# script's exit code as the verdict). Determinism law: NO_COLOR=1 -
# the serial console is a tty, and the battery greps plain bytes.
#
#   ./scripts/supermassive/legs/low.sh --bin /opt/zyclanium/zyclanium

set -Eeuo pipefail

BIN=./zyclanium
if [ "${1:-}" = "--bin" ]; then
	BIN="${2:?--bin wants a path}"
fi

export NO_COLOR=1
export TERM=dumb

PASS=0
FAIL=0

row() {
	# One witness row: the check's name and its verdict.
	if [ "$2" = "PASS" ]; then
		PASS=$((PASS + 1))
	else
		FAIL=$((FAIL + 1))
	fi
	echo "WITNESS: $1 - $2${3:+ ($3)}"
}

check_contains() {
	# check_contains NAME WANT_TEXT -- CMD... : the command must
	# exit with the wanted code (default 0) and its combined output
	# must contain the wanted text.
	local name="$1" want_text="$2" want_rc="${3:-0}"
	shift 3 2>/dev/null || shift $#
	local out rc=0
	out="$("$@" 2>&1)" || rc=$?
	if [ "$rc" -ne "$want_rc" ]; then
		row "$name" FAIL "exit $rc, want $want_rc: ${out:0:160}"
		return 1
	fi
	if ! grep -qF "$want_text" <<<"$out"; then
		row "$name" FAIL "output missed '$want_text': ${out:0:160}"
		return 1
	fi
	row "$name" PASS
	return 0
}

# -- the surface suite --------------------------------------------------

check_contains "-V carries the estate contract" "Signature: Pure eBPF builtin" 0 "$BIN" -V
check_contains "-V carries the depth-matrix line" "Depth-matrix: fp=7e9ff677aac06508 status=verified" 0 "$BIN" -V
check_contains "--help answers" "attach" 0 "$BIN" --help
check_contains "doctor verdicts all green" "checks, 0 failed" 0 "$BIN" doctor
check_contains "status answers detached" "tap: detached" 0 "$BIN" status

# the JSON lanes parse under jq (the typed JSON law)
if "$BIN" --print-json doctor | jq -e '.doctor.verdicts | length >= 5' >/dev/null 2>&1; then
	row "doctor JSON parses under jq" PASS
else
	row "doctor JSON parses under jq" FAIL
fi

# -- the live lifecycle (the point of the lane) -------------------------

check_contains "attach plants the tap" "attached: sched tap (exec + runtime) pinned" 0 "$BIN" attach

# the seven pins landed under the pin dir (ZX5: 2 programs, 2 links,
# 3 maps)
PINS=0
for pin in tap tap_link runtime_tap runtime_tap_link exec_events loss_stats runtime_ns; do
	[ -e "/sys/fs/bpf/zyclanium/$pin" ] && PINS=$((PINS + 1))
done
if [ "$PINS" -eq 7 ]; then
	row "all seven pins landed under /sys/fs/bpf/zyclanium" PASS
else
	row "all seven pins landed under /sys/fs/bpf/zyclanium" FAIL "saw $PINS of 7"
fi

# idempotence: the second attach is the already-attached success shape
check_contains "attach is idempotent" "already attached" 0 "$BIN" attach

# the counters answer and the loss invariant holds
check_contains "status reads the live tap" "tap: attached" 0 "$BIN" status
check_contains "status carries the counters" "events: offered=" 0 "$BIN" status
if "$BIN" --print-json status | jq -e '.status.invariant_holds == true' >/dev/null 2>&1; then
	row "the loss-certificate invariant holds (offered == submitted + dropped)" PASS
else
	row "the loss-certificate invariant holds (offered == submitted + dropped)" FAIL
fi

# the stream: real exec events off the planted tap (the verbose
# lane: the runtime table prints first, the exec lines follow).
rm -f /tmp/witness-events.log
(timeout 4 "$BIN" -v > /tmp/witness-events.log 2>&1) &
READER=$!
sleep 1
# generate execs the tap must observe (every bash -c is an exec)
for i in 1 2 3 4 5 6 7 8; do
	bash -c "exec /bin/true" || true
done
wait "$READER" || true
if grep -qF "exec:" /tmp/witness-events.log && grep -Eq 'exec: [0-9]+ +[0-9]+ +[0-9]+ ' /tmp/witness-events.log; then
	row "the stream delivers real exec events from the booted kernel" PASS \
		"$(grep -cE 'exec: [0-9]+ +[0-9]+ +[0-9]+ ' /tmp/witness-events.log) event lines"
else
	row "the stream delivers real exec events from the booted kernel" FAIL \
		"$(head -3 /tmp/witness-events.log 2>/dev/null | tr '\n' ';')"
fi

# the offered counter moved (the kernel really counted the execs)
if "$BIN" status | grep -qE 'offered=[1-9]'; then
	row "the counters counted the observed execs" PASS
else
	row "the counters counted the observed execs" FAIL "offered stayed zero"
fi

# ZX5 runtime evidence: a busy workload must move the runtime map.
# `yes` burns CPU on this core for 2s while the default run ticks;
# the runtime table must show a non-zero RUNTIME(ms) row and the
# status must show runtime offers > 0 (the tracepoint fired).
rm -f /tmp/witness-runtime.log
(timeout 4 "$BIN" > /tmp/witness-runtime.log 2>&1) &
RUNTIME_READER=$!
sleep 1
yes > /dev/null & YES_PID=$!
sleep 2
kill "$YES_PID" 2>/dev/null || true
wait "$RUNTIME_READER" || true
if grep -Eq '^[0-9]+ +[0-9.]+ +[1-9][0-9]* ' /tmp/witness-runtime.log; then
	row "the runtime table shows non-zero CPU time for a busy process" PASS \
		"$(grep -cE '^[0-9]+ +[0-9.]+ +[1-9][0-9]* ' /tmp/witness-runtime.log) rows with runtime"
else
	row "the runtime table shows non-zero CPU time for a busy process" FAIL \
		"$(head -4 /tmp/witness-runtime.log 2>/dev/null | tr '\n' ';')"
fi
if "$BIN" status | grep -qE 'runtime: offers=[1-9]'; then
	row "the runtime tracepoint fired on this kernel (sched_stat_runtime offers > 0)" PASS
else
	row "the runtime tracepoint fired on this kernel (sched_stat_runtime offers > 0)" FAIL \
		"offers stayed zero - sched_stat_runtime is gated off (CONFIG_SCHEDSTATS/sched_schedstats)"
fi

# the depth matrix in the VM: D4 (the object integrity) must pass -
# the embedded object re-verifies on THIS boot; the verdict class
# follows the build commit's signature state (an unsigned CI HEAD is
# the honest UNSIGNED class, never TAMPERED). The row pin is the
# zyntralium geometry (night-focus-1): the name pads to column 21,
# the status word rides column 23.
SIG_OUT="$("$BIN" sig 2>&1)" || SIG_RC=$? || SIG_RC=0
if grep -qF "D4 object-integrity   pass" <<<"$SIG_OUT" &&
	grep -qE 'verdict: SIGNATURE: (AUTHENTIC|UNSIGNED) \([56]/6 depths verified\)' <<<"$SIG_OUT"; then
	row "sig renders the six depths with D4 verified on this boot" PASS
else
	row "sig renders the six depths with D4 verified on this boot" FAIL "${SIG_OUT:0:160}"
fi

# the refusal family and the exit-code law
check_contains "show-process refuses honestly" "not implemented in M0a" 1 "$BIN" show-process 1
check_contains "--check-update refuses honestly" "not implemented in M0a" 1 "$BIN" --check-update
check_contains "a bad flag is a usage error (exit 2)" "not one of rgb256|oklab|legacy" 2 "$BIN" --force-color nope
check_contains "an out-of-range value is a usage error" "out of range" 2 "$BIN" --realtime 0

# the sweep: detach unpins everything, the estate is empty after
check_contains "detach sweeps the tap" "detached: every pin swept" 0 "$BIN" detach
if [ ! -e /sys/fs/bpf/zyclanium ]; then
	row "the pin estate is empty after detach" PASS
else
	row "the pin estate is empty after detach" FAIL "pins remain: $(ls /sys/fs/bpf/zyclanium 2>/dev/null | tr '\n' ' ')"
fi
check_contains "detach is idempotent" "already detached" 0 "$BIN" detach
check_contains "status is detached after the sweep" "tap: detached" 0 "$BIN" status

# -- the verdict --------------------------------------------------------

echo "WITNESS: the M0a surface suite on $(uname -r) - $PASS passed, $FAIL failed"
if [ "$FAIL" -ne 0 ]; then
	exit 1
fi
exit 0
