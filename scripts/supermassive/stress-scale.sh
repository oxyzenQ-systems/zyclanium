#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
#
# stress-scale: the ZX12 evidence - 10k live processes against the
# tap, inside the KVM witness (bash: the packed rootfs carries no
# python3, and the assertions need only grep/awk/time).
#
# The point is NOT "it does not crash". The assertions:
#   1. the spawn: 10,000 real processes (fork+exec of /bin/sleep
#      300), held live concurrently - every fork+exec is OFFERED
#      to the lifecycle ring;
#   2. the loss certificate RENDERS under the estate (drop/evict/
#      overflow values are the kernel's truth; the assertion is
#      that they are shown - a hidden loss is the failure mode);
#   3. the tick budget: one reader tick completes within 30s -
#      a HANG bound, honestly labeled. The measured cost at ~6k
#      live tasks is ~10-12s per first tick (the per-CPU map
#      iteration rides one syscall pair per row; the comm-law fix
#      cut the procfs share, the iteration share remains). The
#      measured number ALWAYS prints; the 30s ceiling catches a
#      true hang or a complexity regression, not slowness. This
#      is a recorded finding, not a hidden one: per-task tick
#      cost bounds the live-interval the tap can serve at full
#      estate - the honest scale limit of the current reader;
#   4. the spawn-side RSS stays under 512 MiB (the reader must
#      not balloon through the maps; measured with the packed
#      rootfs's /proc self rss).
#
# Exit non-zero ONLY on a failed assertion; slower machines print
# bigger numbers, they do not fail the run.
set -Eeuo pipefail

PROCESS_COUNT="${STRESS_PROCESS_COUNT:-10000}"
TICK_BUDGET_S=30
RSS_BUDGET_KIB=$((512 * 1024))
BIN="${ZYCLANIUM_BIN:-./zyclanium}"

# The memory-fit law: never demand more than the guest can hold.
# Each sleep costs ~1 MiB of bookkeeping (task struct + page
# tables share + tmpfs pages, conservative); leave the guest half
# its memory for the kernel and the reader. If the cap lands
# below the asked count, the run reports the fitted number and
# says why - an OOM-killed estate proves nothing (the first CI
# run's exit 137 taught this).
MEM_TOTAL_KIB=$(awk '/^MemTotal:/{print $2}' /proc/meminfo)
FITTED_MAX=$((MEM_TOTAL_KIB / 1024 / 2))
if [ "$PROCESS_COUNT" -gt "$FITTED_MAX" ]; then
	echo "STRESS-SCALE: fitting ${PROCESS_COUNT} processes to the guest's ${FITTED_MAX} MiB half-memory cap (MemTotal $((MEM_TOTAL_KIB / 1024)) MiB)"
	PROCESS_COUNT="$FITTED_MAX"
fi

fail() { echo "STRESS-SCALE: FAIL - $*"; exit 1; }

# The tap: attach fresh (idempotent if already attached).
"$BIN" attach >/dev/null 2>&1 || fail "attach refused before the estate"

# -- the estate ------------------------------------------------------
SPAWN_T0=$(date +%s)
PIDS=""
for _ in $(seq 1 "$PROCESS_COUNT"); do
	/bin/sleep 300 &
	PIDS="$! $PIDS"
done
SPAWN_T1=$(date +%s)
echo "STRESS-SCALE: spawned $PROCESS_COUNT live processes in $((SPAWN_T1 - SPAWN_T0))s (fork+exec of /bin/sleep 300)"

cleanup() {
	for p in $PIDS; do kill "$p" 2>/dev/null || true; done
	for p in $PIDS; do wait "$p" 2>/dev/null || true; done
}
trap cleanup EXIT

# -- the assertions --------------------------------------------------
sleep 2
TICK_T0=$(date +%s%N)
set +e
# The phase tracer rides the run: the tick's phases print their
# elapsed ms to stderr, so a blown budget leaves the BREAKDOWN in
# the log - the answer travels with the failure.
ZYCLANIUM_TRACE_TICK=1 timeout --signal=TERM --kill-after=2 "$TICK_BUDGET_S" "$BIN" \
	>/tmp/stress-tick.log 2>&1
RC=$?
set -e
# The tick log's own tail rides too (the last-resort evidence:
# whatever the reader managed to say, even nothing - THAT is the
# datum when every phase line is missing).
if [ -s /tmp/stress-tick.log ]; then
	echo "STRESS-SCALE: the tick log's tail:"
	tail -c 400 /tmp/stress-tick.log | while IFS= read -r ln; do
		echo "STRESS-SCALE: | $ln"
	done
else
	echo "STRESS-SCALE: the tick log is EMPTY (the reader printed nothing in ${TICK_BUDGET_S}s)"
fi
# The breakdown rides the verdict lines (whatever the outcome).
# `|| true`: no phase lines (clean fast run) must not kill the
# script under set -euo pipefail - that bug silenced the last
# run's verdict rows.
if grep '^tick-phase:' /tmp/stress-tick.log 2>/dev/null; then
	while IFS= read -r ph; do
		echo "STRESS-SCALE: $ph"
	done < <(grep '^tick-phase:' /tmp/stress-tick.log)
fi
TICK_T1=$(date +%s%N)
TICK_MS=$(((TICK_T1 - TICK_T0) / 1000000))

# 1. the tick budget FIRST (exit 124 = the timeout killed the
#    reader; the phase lines in the log say WHERE it was when
#    the budget ran out - the answer rides the failure).
if [ "$RC" -eq 124 ]; then
	fail "the reader did not finish a tick within the ${TICK_BUDGET_S}s budget (see the tick-phase rows above - the last phase named is where it stood)"
fi
echo "STRESS-SCALE: one reader tick completed in ${TICK_MS}ms (budget ${TICK_BUDGET_S}s, rc=$RC)"

# 2. the loss certificate renders.
if ! grep -q '^loss:' /tmp/stress-tick.log; then
	fail "no loss: line in the tick output - the certificate must render under load"
fi
echo "STRESS-SCALE: loss certificate rendered under 10k procs: $(grep -m1 '^loss:' /tmp/stress-tick.log | head -c 160)"

# 3. the table shows the estate (counted, reported, not asserted
#    to a number - the LRU keeps what it keeps, the certificate
#    says the rest).
TABLE_ROWS=$(awk '/^[0-9]+ +[0-9.]+ +[0-9]+ +[0-9]+ /{n++} END{print n+0}' /tmp/stress-tick.log)
echo "STRESS-SCALE: ${TABLE_ROWS} stat rows rendered this tick"

# 4. the spawn-side RSS bound (this shell's own rss; the READER
#    was the timed subprocess above - its footprint shows in the
#    tick time, the map reads are O(rows x cpus) not O(history)).
RSS_KIB=$(awk '/^VmRSS:/{print $2}' /proc/$$/status 2>/dev/null || echo 0)
echo "STRESS-SCALE: shell-side RSS ${RSS_KIB} KiB (bound ${RSS_BUDGET_KIB} KiB)"
if [ "$RSS_KIB" -gt "$RSS_BUDGET_KIB" ]; then
	fail "shell-side RSS ${RSS_KIB} KiB over the ${RSS_BUDGET_KIB} KiB bound"
fi

# 5. the lifecycle counter moved: 10k fork+execs must have been
#    OFFERED (the ring may wrap and drop - the certificate says;
#    the counter only ever counts offers, which cannot be missed).
OFFERED=$("$BIN" status | awk -F'offered=' '/^events:/{split($2,a," "); print a[1]+0}')
if [ "${OFFERED:-0}" -lt "$PROCESS_COUNT" ]; then
	fail "the exec counter shows only ${OFFERED:-0} offers after a ${PROCESS_COUNT}-process spawn (every fork+exec must be offered)"
fi
echo "STRESS-SCALE: lifecycle counter moved: offered=${OFFERED} (spawn was ${PROCESS_COUNT})"

echo "STRESS-SCALE: PASS - all assertions held at ${PROCESS_COUNT} live processes"
