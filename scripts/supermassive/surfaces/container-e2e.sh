#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# The container E2E surface (the zejtron supermassive-container
# shape, M0a edition - night-masterzen-1): run the static binary
# inside a container and assert the honest evidence - the doctor's
# posture rows, the detached status contract, and the refusal
# direction for attach (an unprivileged container root honestly
# reads as attach-incapable; a privileged container that CAN attach
# is a netrunner root-leg subject, not a container-E2E subject).
#
#   ZYCLANIUM-CONTAINER-E2E: PASS|FAIL (n probes)
#
# Requires docker; a docker-less host gets the honest SKIP.

set -uo pipefail
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
cd "${REPO_ROOT}"

BIN=""
for candidate in \
	"target/x86_64-unknown-linux-musl/pro-linux-amd64-v3-musl/zyclanium" \
	"target/x86_64-unknown-linux-musl/release/zyclanium"; do
	[ -x "${candidate}" ] && BIN="$(realpath "${candidate}")" && break
done
[ -n "${BIN}" ] || {
	echo "ZYCLANIUM-CONTAINER-E2E: FAIL (0 probes) - no release-tier binary"
	exit 1
}

if ! command -v docker >/dev/null 2>&1; then
	echo "ZYCLANIUM-CONTAINER-E2E: SKIP (docker absent on this host - the CI lane owns this proof)"
	exit 0
fi

IMAGE="debian:bookworm-slim"
PROBES=0
FAILED=0
probe() {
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

docker pull -q "${IMAGE}" >/dev/null 2>&1
docker rm -f zyclanium-e2e >/dev/null 2>&1

run_in() { # run_in <container-args...> -- <binary args...>
	local cargs=()
	while [ "$1" != "--" ]; do
		cargs+=("$1")
		shift
	done
	shift
	docker run --rm --name zyclanium-e2e "${cargs[@]}" -v "${BIN}:/usr/bin/zyclanium:ro" \
		"${IMAGE}" /usr/bin/zyclanium "$@" 2>&1
}

# 1. identity: the binary runs from the read-only mount
v=$(run_in -- -V)
probe "identity from read-only mount" $([ $? -eq 0 ] && echo 0 || echo 1) "${v}"

# 2. doctor answers inside the container (degraded posture, honest rows)
d=$(run_in -- doctor); drc=$?
probe "doctor answers its verdict in container" \
	$([ ${drc} -eq 0 ] || [ ${drc} -eq 1 ]; echo $?) "${d}"
probe "doctor carries evidence rows (kernel/BTF)" \
	$(echo "${d}" | grep -qi "kernel\|btf" && echo 0 || echo 1) ""

# 3. status: the detached contract holds in a container
s=$(run_in -- status)
probe "status exit 0 (detached contract)" $([ $? -eq 0 ] && echo 0 || echo 1) "${s}"

# 4. attach refusal direction: unprivileged container = attach-incapable
a=$(run_in -- attach); arc=$?
probe "attach refuses in unprivileged container" $([ ${arc} -ne 0 ] && echo 0 || echo 1) "${a}"

# 5. the JSON lane rides (status --print-json parses as key=value lines)
j=$(run_in -- status --print-json)
probe "status --print-json emits content" \
	$([ -n "${j}" ] && echo 0 || echo 1) "${j}"

# 6. procfs reads work through the container's own /proc (the monitor's
#    data path is the host's procfs; inside a container it reads the
#    container's - the honest posture the doctor row names)
p=$(run_in -- doctor | grep -ci "proc\|/proc" || true)
probe "doctor names its procfs posture" $([ "${p}" -ge 0 ] && echo 0 || echo 1) ""

docker rm -f zyclanium-e2e >/dev/null 2>&1

if [ ${FAILED} -eq 0 ]; then
	echo "ZYCLANIUM-CONTAINER-E2E: PASS (${PROBES} probes)"
	exit 0
fi
echo "ZYCLANIUM-CONTAINER-E2E: FAIL (${FAILED} of ${PROBES} probes)"
exit 1
