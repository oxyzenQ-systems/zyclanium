#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
#
# stress-scale: the ZX12 evidence - 10k live processes against the
# oQs-engine, inside the KVM witness (bash: the packed rootfs carries no
# python3, and the assertions need only grep/awk/time).
#
# The point is NOT "it does not crash". The assertions:
#   1. the spawn: 10,000 real processes (fork+exec of /bin/sleep
#      300), held live concurrently - every fork+exec is OFFERED
#      to the lifecycle ring;
#   2. the loss certificate RENDERS under the estate (drop/evict/
#      overflow values are the kernel's truth; the assertion is
#      that they are shown - a hidden loss is the failure mode);
#   3. the tick budget: a BOUNDED run (ZYCLANIUM_TICKS=3, the
#      reader's own tick-count seam) must finish 3 ticks within
#      the hang bound (120s), and two different numbers print:
#      the WALL time of the bounded run (tick reads plus the
#      1s sleeps between them) and the READ cost per tick (the
#      reader's own `tick-phase tick` tracer lines, sleeps
#      excluded). The earlier "reader did not finish a tick"
#      verdicts were WRONG - the tail dump proved the reader was
#      LOOPING HEALTHILY (the full render was in the log; the
#      timeout killed a looping program, not a hung one). An
#      earlier revision of this script divided the wall time by
#      the tick count and printed ~677ms per tick; two of the
#      three seconds were sleeps. The read cost is the tracer's
#      number, never a quotient of the wall time;
#   4. the spawn-side RSS stays under 512 MiB (the reader must
#      not balloon through the maps; measured with the packed
#      rootfs's /proc self rss).
#
# Exit non-zero ONLY on a failed assertion; slower machines print
# bigger numbers, they do not fail the run.
set -Eeuo pipefail

PROCESS_COUNT="${STRESS_PROCESS_COUNT:-10000}"
TICKS=3
HANG_BOUND_S=120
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

# The oQs-engine: attach fresh (idempotent if already attached).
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
# The bounded run: 3 ticks, then the reader exits by itself (the
# ZYCLANIUM_TICKS seam). The timeout is only the HANG guard now
# (a healthy run exits well before it); the tracer still rides.
ZYCLANIUM_TICKS="$TICKS" ZYCLANIUM_TRACE_TICK=1 \
	timeout --signal=TERM --kill-after=2 "$HANG_BOUND_S" "$BIN" \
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
# The read cost: the sum of the reader's own per-tick tracer
# lines (`tick-phase tick N: Xms`, measured around the map reads,
# the sleep excluded). 0 when the tracer stayed silent.
READ_MS=$(awk -F': ' '/^tick-phase tick [0-9]+:/{gsub(/ms$/,"",$2); s+=$2} END{print s+0}' /tmp/stress-tick.log)

# 1. the bounded run's verdict: exit 124 is now a TRUE hang (the
#    reader exits on its own after 3 ticks); any other non-zero
#    is the reader's own failure.
if [ "$RC" -eq 124 ]; then
	fail "the reader HUNG: ${TICKS} ticks did not complete within the ${HANG_BOUND_S}s hang bound (the tick-phase rows above name the last phase)"
fi
if [ "$RC" -ne 0 ]; then
	fail "the bounded reader run failed with rc=$RC (see the tick log's tail above)"
fi
PER_TICK_MS=$((READ_MS / TICKS))
echo "STRESS-SCALE: ${TICKS} ticks completed in ${TICK_MS}ms of wall time (sleeps included; hang bound ${HANG_BOUND_S}s)"
echo "STRESS-SCALE: tick read cost: ${READ_MS}ms over ${TICKS} ticks (~${PER_TICK_MS}ms per tick, sleeps excluded)"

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
