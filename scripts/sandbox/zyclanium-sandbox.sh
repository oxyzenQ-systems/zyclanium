#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# The zyclanium kernel-witness sandbox (the zejtron kernel-floor
# sandbox, ported at M0a scale): the local KVM micro-VM that boots a
# REAL kernel and runs the witness battery inside it, as root - a
# rootless-built initramfs (scripts/sandbox/rootfs-pack.py: ubuntu
# 22.04 base + iproute2/jq by real dependency resolution + the repo
# checkout + the payload binary; no docker, no host root, no install
# into the host). The kernel-witness CI lane
# (.github/workflows/supermassive-kernel-witnesses.yml) rides this
# same entrypoint on a hosted runner with KVM - CI cannot drift from
# the operator's tool because they are the same code path.
#
# --kernel NAME opens the witness lane: floor resolves the jammy GA
# 5.15.0 kernel (the strict identity gate - the lane boots the exact
# documented floor); jammy/noble resolve those suites' GA kernels;
# mainline-7.4 resolves the frozen mainline 7.4 GA build (the
# newest-kernel witness the owner asked the CI to carry); a PATH is
# any local vmlinuz. The witnesses and PATHs ride the report lane
# (the init reports the floor direction instead of gating the
# identity, and the payload's exit code is the verdict).
#
# Usage:
#   scripts/sandbox/zyclanium-sandbox.sh --battery   # the witness leg, root, in the VM
#   scripts/sandbox/zyclanium-sandbox.sh --run <cmd...> # any root-requiring command, in the VM
#   scripts/sandbox/zyclanium-sandbox.sh --shell     # interactive root bash on the VM console
#   scripts/sandbox/zyclanium-sandbox.sh --self-test # rootless preflight + packer self-test
#
# Options:
#   --kernel floor|jammy|noble|mainline-7.4|PATH
#                           floor = the jammy GA 5.15.0 kernel on the
#                           strict identity lane (the default, the
#                           lane's point). jammy/noble resolve those
#                           suites' GA kernels; mainline-7.4 resolves
#                           the pinned frozen mainline 7.4 GA build;
#                           PATH is any local vmlinuz. The witness
#                           names and PATH ride the report lane
#   --binary PATH           the zyclanium payload binary (default: the
#                           newest repo build - every cargo alias
#                           output is a candidate)
#   --extra HOST:GUEST      overlay one host file into the image
#                           (repeatable; GUEST is relative to /)
#   --envelope low|best     low = quarter cores / eighth RAM
#                           (default); best = every core / three
#                           quarters
#   --net                   user-mode networking (default OFF - the
#                           suite is loopback-only, the VM contract)
#   --timeout SECONDS       outer VM budget (default 1800)
#   --keep                  keep the boot log at $CACHE/vm.log
#
# Requirements: qemu-system-x86_64, python3, git. /dev/kvm is
# OPTIONAL: without it the VM boots under TCG software emulation
# (-cpu max) with a loud warning - slower, but every check still
# runs and reports. The binary probe prefers a static musl build
# under TCG (the native-CPU and v3/v4 shapes may SIGILL under
# emulation's -cpu max).

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
CACHE="${ZYCLANIUM_SANDBOX_CACHE:-${HOME}/.cache/zyclanium-sandbox}"

KERNEL="floor"
BINARY=""
EXTRAS=()
ENVELOPE="low"
NET=0
TIMEOUT=1800
KEEP=0
MODE=""

note() { echo "[sandbox] $*"; }
die() {
	echo "[sandbox] FAIL: $*" >&2
	exit 1
}

usage() {
	# The usage block only - the copyright and design notes above it
	# are not CLI help. The end marker owns the slice.
	sed -n 's/^# //p' "${BASH_SOURCE[0]}" |
		sed -n '/^Usage:/,/^Requirements:/p' |
		sed '/^Requirements:/d' |
		sed '/^$/d'
	exit "${1:-0}"
}

# -- arguments --------------------------------------------------------
while [ $# -gt 0 ]; do
	case "$1" in
	--battery)
		MODE="battery"
		shift
		;;
	--shell)
		MODE="shell"
		shift
		;;
	--run)
		MODE="run"
		shift
		break
		;;
	--kernel)
		KERNEL="${2:?}"
		shift 2
		;;
	--binary)
		BINARY="${2:?}"
		shift 2
		;;
	--extra)
		EXTRAS+=("${2:?}")
		shift 2
		;;
	--envelope)
		ENVELOPE="${2:?}"
		shift 2
		;;
	--net)
		NET=1
		shift
		;;
	--timeout)
		TIMEOUT="${2:?}"
		shift 2
		;;
	--keep)
		KEEP=1
		shift
		;;
	--self-test)
		MODE="selftest"
		shift
		;;
	-h | --help) usage 0 ;;
	*)
		echo "unknown flag: $1" >&2
		usage 2
		;;
	esac
done

# --run owns the rest of argv as ONE command line (an empty --run
# would pack a payload that ran nothing and still reported PASS).
if [ "${MODE}" = "run" ] && [ $# -eq 0 ]; then
	die "--run needs a command (e.g. --run ./zyclanium doctor)"
fi

# -- self-test: rootless, no VM, no boot ------------------------------
if [ "$MODE" = "selftest" ]; then
	note "self-test (rootless: syntax, packer units, tool presence - no VM boot)"
	if bash -n "${BASH_SOURCE[0]}"; then
		note "entrypoint bash syntax" OK
	else
		die "entrypoint bash syntax"
	fi
	if bash -n "${SCRIPT_DIR}/sandbox-init.sh"; then
		note "init bash syntax" OK
	else
		die "init bash syntax"
	fi
	if bash -n "${REPO_ROOT}/scripts/supermassive/legs/low.sh"; then
		note "battery bash syntax" OK
	else
		die "battery bash syntax"
	fi
	python3 "${SCRIPT_DIR}/rootfs-pack.py" self-test || die "packer self-test"
	for tool in qemu-system-x86_64 python3 git; do
		if command -v "$tool" >/dev/null 2>&1; then
			note "tool $tool present (OK)"
		else
			note "tool $tool MISSING - needed to boot (install qemu-system-x86 etc.)"
		fi
	done
	if [ -w /dev/kvm ]; then
		note "/dev/kvm usable - KVM acceleration"
	else
		note "/dev/kvm absent - TCG software emulation (slower; prefer the musl binary)"
	fi
	note "self-test done (all checks above are advisory; the packer units are the verdict)"
	exit 0
fi

# -- preflight ---------------------------------------------------------
[ "$MODE" = "run" ] || [ "$MODE" = "shell" ] || [ "$MODE" = "battery" ] || usage 2

command -v qemu-system-x86_64 >/dev/null 2>&1 ||
	die "qemu-system-x86_64 not found - install it (Debian/Ubuntu: apt install qemu-system-x86)"
command -v python3 >/dev/null 2>&1 || die "python3 not found"
command -v git >/dev/null 2>&1 || die "git not found"

mkdir -p "${CACHE}"

# Acceleration: KVM host-passthrough when available (the CI contract
# - "native" is honest under -cpu host), else TCG with -cpu max and a
# loud warning (native-CPU and v3/v4 binaries may SIGILL under
# emulation; the binary probe prefers a static build for this
# reason).
ACCEL_FLAGS=(-machine "q35,accel=kvm" -cpu host)
if [ ! -w /dev/kvm ]; then
	note "WARNING: /dev/kvm not usable - falling back to TCG software emulation."
	note "         Slower, and the native/v3/v4 builds may SIGILL; the binary probe"
	note "         prefers a static musl build for this reason."
	ACCEL_FLAGS=(-machine "q35,accel=tcg" -cpu max)
fi

# -- the binary payload -------------------------------------------------
# The probe speaks the repo's build-alias discipline: every cargo
# alias output (.cargo/config.toml) is a candidate and among the ones
# that exist the NEWEST mtime wins ("pack what was just built").
newest_binary() {
	local best="" cand
	for cand in "$@"; do
		if [ -x "${cand}" ] && { [ -z "${best}" ] || [ "${cand}" -nt "${best}" ]; }; then
			best="${cand}"
		fi
	done
	if [ -n "${best}" ]; then
		printf '%s\n' "${best}"
	fi
}

if [ -z "${BINARY}" ]; then
	MUSL_DIR="${REPO_ROOT}/target/x86_64-unknown-linux-musl"
	BINARY="$(newest_binary \
		"${MUSL_DIR}/pro-native-musl/zyclanium" \
		"${MUSL_DIR}/pro-linux-amd64-v3-musl/zyclanium" \
		"${MUSL_DIR}/pro-linux-amd64-v4-musl/zyclanium" \
		"${MUSL_DIR}/release/zyclanium")"
fi
[ -n "${BINARY}" ] && [ -x "${BINARY}" ] ||
	die "no zyclanium binary - build one (cargo pro-linux-amd64-v3-musl --locked) or pass --binary PATH"
note "binary: ${BINARY}"

# -- the kernel ---------------------------------------------------------
# The lane rides the kernel choice: floor resolves the documented
# floor kernel (the strict identity lane); a witness name resolves
# that suite's kernel and a PATH is any local vmlinuz - both are the
# report lane, the init reporting the floor direction instead of
# gating the identity. One table in the packer owns every resolution.
LANE="floor"
case "${KERNEL}" in
floor)
	VMLINUZ="$(python3 "${SCRIPT_DIR}/rootfs-pack.py" kernel --suite floor --cache "${CACHE}")" ||
		die "kernel resolution failed"
	;;
jammy | noble | mainline-7.4)
	VMLINUZ="$(python3 "${SCRIPT_DIR}/rootfs-pack.py" kernel --suite "${KERNEL}" --cache "${CACHE}")" ||
		die "kernel resolution failed"
	LANE="arbitrary"
	;;
*)
	VMLINUZ="${KERNEL}"
	LANE="arbitrary"
	;;
esac
[ -f "${VMLINUZ}" ] || die "kernel not found: ${VMLINUZ}"
note "kernel: ${VMLINUZ} (lane: ${LANE})"

# -- the payload script (packed into the image; the init runs it) ------
PAYLOAD="$(mktemp "${CACHE}/payload.XXXXXX.sh")"
trap 'rm -f "${PAYLOAD}"' EXIT
case "${MODE}" in
battery)
	cat >"${PAYLOAD}" <<'EOF'
#!/usr/bin/env bash
# The witness leg, root, inside the micro-VM: the FULL M0a surface
# suite against the packed binary, on the booted kernel (the floor
# lane: the exact documented 5.15.0; the report lane: whatever
# --kernel named - a witness preset or a PATH). Each row is a witness
# verdict; the init relays the final one.
set -u
cd /opt/zyclanium
bash scripts/supermassive/legs/low.sh --bin /opt/zyclanium/zyclanium
rc=$?
if [ "$rc" -eq 0 ]; then
        verdict=PASS
else
        verdict=FAIL
fi
echo "SANDBOX-RESULT: the witness battery (full M0a suite, root, booted kernel) - $verdict"
[ "$rc" -eq 0 ]
EOF
	;;
shell)
	cat >"${PAYLOAD}" <<'EOF'
#!/usr/bin/env bash
# Interactive root shell on the serial console; exit to end the VM.
export TERM=linux
cd /opt/zyclanium
echo "zyclanium kernel-witness sandbox - root shell in a throwaway kernel ($(uname -r))"
echo "repo at /opt/zyclanium, binary at /opt/zyclanium/zyclanium - exit ends the VM."
bash -i
EOF
	;;
run)
	{
		echo '#!/usr/bin/env bash'
		echo 'set -u'
		echo 'cd /opt/zyclanium'
		# shellcheck disable=SC2016  # the payload expands TERM at ITS runtime
		echo 'export TERM=${TERM:-dumb}'
		# Each argument quoted verbatim - no eval, no shell parsing.
		quote() { printf '%q ' "$1"; }
		{ printf 'bash -c %s' "$(quote "$*")"; }
		echo
	} >"${PAYLOAD}"
	;;
esac
chmod +x "${PAYLOAD}"

# -- the initramfs (rootless build, cached debs make re-runs fast) -----
INITRD="${CACHE}/initrd.gz"
note "building the initramfs (first run downloads ~100 MiB, cached afterwards)..."
EXTRA_ARGS=()
for extra in "${EXTRAS[@]}"; do
	EXTRA_ARGS+=(--extra "${extra}")
done
python3 "${SCRIPT_DIR}/rootfs-pack.py" initrd \
	--cache "${CACHE}" \
	--repo "${REPO_ROOT}" \
	--binary "${BINARY}" \
	--init "${SCRIPT_DIR}/sandbox-init.sh" \
	--payload "${PAYLOAD}" \
	--lane "${LANE}" "${EXTRA_ARGS[@]}" || die "initramfs build failed"
[ "${KEEP}" -eq 1 ] || rm -f "${PAYLOAD}"
trap - EXIT
note "initramfs: ${INITRD}"

# -- the envelope (the low leg's math, the CI twin's shape) -------------
CORES="$(nproc)"
TOTAL_MB="$(free -m | awk '/^Mem:/{print $2}')"
case "${ENVELOPE}" in
low)
	SMP=$((CORES / 4))
	[ "$SMP" -lt 1 ] && SMP=1
	MEM=$((TOTAL_MB / 8))
	[ "$MEM" -lt 1024 ] && MEM=1024
	;;
best)
	SMP="$CORES"
	MEM=$((TOTAL_MB * 3 / 4))
	;;
*)
	die "unknown envelope: ${ENVELOPE} (low|best)"
	;;
esac
note "envelope: ${SMP} vCPU / ${MEM} MB (${ENVELOPE}, of ${CORES} cores / ${TOTAL_MB} MB)"

# -- boot ---------------------------------------------------------------
NET_FLAGS=()
if [ "$NET" -eq 1 ]; then
	NET_FLAGS=(-netdev "user,id=n0" -device "virtio-net-pci,netdev=n0")
	note "user-mode networking ON (egress through the host)"
fi
VM_LOG="${CACHE}/vm.log"
note "booting the ${LANE}-lane micro-VM (timeout ${TIMEOUT}s; serial console follows)..."
set +e
timeout "${TIMEOUT}" qemu-system-x86_64 \
	"${ACCEL_FLAGS[@]}" \
	-m "${MEM}" -smp "${SMP}" \
	-device isa-debug-exit,iobase=0xf4,iosize=0x04 \
	-kernel "${VMLINUZ}" \
	-initrd "${INITRD}" \
	-append "console=ttyS0 panic=-1" \
	"${NET_FLAGS[@]}" \
	-nographic -no-reboot 2>&1 | tee "${VM_LOG}"
QEMU_RC=${PIPESTATUS[0]}
set -e

# rc 0 = a natural poweroff; rc 1 = the guest's deliberate
# isa-debug-exit (the verdict rides the SANDBOX-* sentinel lines).
# Anything else - the timeout (124), a KVM init failure - fails HERE.
if [ "$QEMU_RC" -ne 0 ] && [ "$QEMU_RC" -ne 1 ]; then
	echo "[sandbox] FAIL: qemu exited ${QEMU_RC} - log tail:"
	tail -40 "${VM_LOG}"
	exit 1
fi

# -- the verdict (the sentinel lines are the contract) ------------------
echo "-- sandbox verdicts --"
grep -E '^SANDBOX-(RESULT|VERDICT)|^WITNESS:' "${VM_LOG}" || true
# The silent-death diagnosis: when the battery dies between two
# row prints, the xtrace tail names the exact command (the tracer
# lives in the battery itself; this relays its last lines).
if grep -q 'SANDBOX-VERDICT: FAIL' "${VM_LOG}" 2>/dev/null; then
	echo "--- battery xtrace tail (the death point) ---"
	grep -a 'bash-xtrace\|^+ ' "${VM_LOG}" 2>/dev/null | tail -8 || true
fi
if grep -q '^SANDBOX-VERDICT: PASS' "${VM_LOG}"; then
	echo "[sandbox] OK: the payload ran green inside the ${LANE}-lane micro-VM"
	exit 0
fi
echo "[sandbox] FAIL: the VM did not report PASS (log: ${VM_LOG})"
exit 1
