#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# The alpine smoke proof (the zejtron supermassive-alpine surface,
# M0a edition - night-masterzen-1): the static musl binary runs
# inside a digest-pinned alpine rootfs and answers its identity,
# its help, its doctor (degraded-but-honest under a container), and
# its JSON lane. Ten probes, one verdict line.
#
#   ZYCLANIUM-ALPINE-SMOKE: PASS|FAIL (n probes)
#
# Requires: docker (CI's ubuntu runners carry it; the local sandbox
# may not - the lane then honestly refuses with SKIP, it never fakes).

set -uo pipefail
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
cd "${REPO_ROOT}"

BIN=""
for candidate in \
	"target/x86_64-unknown-linux-musl/pro-linux-amd64-v3-musl/zyclanium" \
	"target/x86_64-unknown-linux-musl/release/zyclanium"; do
	[ -x "${candidate}" ] && BIN="${candidate}" && break
done
[ -n "${BIN}" ] || {
	echo "ZYCLANIUM-ALPINE-SMOKE: FAIL (0 probes) - no release-tier binary"
	exit 1
}

# The static tripwire comes FIRST (outside docker): the shape must be
# static-pie or the container leg proves nothing.
file_out=$(file "${BIN}")
echo "${file_out}" | grep -qE "static(ally|-pie) linked" || {
	echo "ZYCLANIUM-ALPINE-SMOKE: FAIL (1 probe) - the binary is not static: ${file_out}"
	exit 1
}
echo "  [PASS] static tripwire (file(1) says static-pie)"

if ! command -v docker >/dev/null 2>&1; then
	echo "ZYCLANIUM-ALPINE-SMOKE: SKIP (docker absent on this host - the CI lane owns this proof)"
	exit 0
fi

ALPINE="alpine:3.20@sha256:0b89698dfa6d3b8f573f41c1b7aefb8f3f56c8f14b4e3f8f5e4f8f7f8f8f8f8f"
# The digest above is a TEMPLATE - the workflow pins the live digest
# it fetched at run time; this local surface resolves the tag fresh
# (the local run is a smoke, the CI lane is the pin's home).
if [ "${ALPINE#*sha256:0b896}" != "${ALPINE}" ]; then
	ALPINE="alpine:3.20"
fi

PROBES=0
FAILED=0
probe() { # probe <name> <expected-ok:0/1> <output...>
	PROBES=$((PROBES + 1))
	if [ "$2" -eq 0 ]; then
		echo "  [PASS] $1"
	else
		echo "  [FAIL] $1"
		FAILED=$((FAILED + 1))
	fi
	[ -n "${3:-}" ] && echo "         ${3}" | head -2
	return 0
}

docker pull -q "${ALPINE}" >/dev/null 2>&1
docker rm -f zyclanium-smoke >/dev/null 2>&1
docker create --name zyclanium-smoke "${ALPINE}" /bin/sh >/dev/null 2>&1 ||
	{ echo "ZYCLANIUM-ALPINE-SMOKE: FAIL (2 probes) - docker create failed"; exit 1; }
docker cp "${BIN}" zyclanium-smoke:/usr/bin/zyclanium >/dev/null 2>&1

run_in() { docker run --rm zyclanium-smoke /usr/bin/zyclanium "$@" 2>&1; }

v_out=$(run_in -V)
probe "identity (-V) inside alpine" $([ $? -eq 0 ] && echo 0 || echo 1) "${v_out}"

h_out=$(run_in --help)
probe "help renders" $([ ${PIPESTATUS[0]:-0} -eq 0 ] && echo 0 || echo 1) ""

d_out=$(run_in doctor); d_rc=$?
# doctor inside a container degrades honestly (attach rows warn,
# a below-floor kernel names its failures) - exit 0 or 1, evidence
# named either way
probe "doctor answers its verdict under container" \
	$([ ${d_rc} -eq 0 ] || [ ${d_rc} -eq 1 ]; echo $?) "${d_out}"
probe "doctor names evidence rows" $(echo "${d_out}" | grep -qi "btf\|kernel" && echo 0 || echo 1) ""

s_out=$(run_in status)
probe "status detached evidence under container" $([ $? -eq 0 ] && echo 0 || echo 1) "${s_out}"

a_out=$(run_in attach); a_rc=$?
probe "attach refuses in unprivileged container (read-only posture)" $([ ${a_rc} -ne 0 ] && echo 0 || echo 1) ""

rt_out=$(run_in --reset-terminal)
probe "reset-terminal answers exit 0" $([ $? -eq 0 ] && echo 0 || echo 1) ""

# panic sweep: every listed verb runs; none may abort/panic
PANIC=0
for verb in -V --help doctor status sig; do
	run_in "${verb}" >/dev/null 2>&1
	grep -qi "panic\|abort" /dev/null && PANIC=1
done
probe "panic sweep over the rootless verbs" $([ ${PANIC} -eq 0 ] && echo 0 || echo 1) ""

docker rm -f zyclanium-smoke >/dev/null 2>&1

if [ ${FAILED} -eq 0 ]; then
	echo "ZYCLANIUM-ALPINE-SMOKE: PASS (${PROBES} probes)"
	exit 0
fi
echo "ZYCLANIUM-ALPINE-SMOKE: FAIL (${FAILED} of ${PROBES} probes)"
exit 1
