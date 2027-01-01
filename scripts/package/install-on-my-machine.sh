#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# The owner's one-click install (the zyntralium installer template,
# zyclanium edition, night-masterzen-1).
#
#   1. Linux only, amd64 only (the only shapes zyclanium ships).
#   2. CPU detect: x86-64-v4 if the core carries the AVX-512 baseline,
#      else x86-64-v3 if it carries the AVX2 baseline, else refuse -
#      a below-floor build is not the release shape and would lie
#      about the tier its name carries.
#   3. Build: cargo pro-linux-amd64-v{3,4}-musl - the parity-checked
#      aliases (the same flags the release lane ships; never a bare
#      cargo build, which would reuse a different optimization tier
#      and break the local/release parity the lanes prove).
#   4. Install: /usr/bin/zyclanium (one path, no shadow), after
#      removing any stale ~/.local/bin copy that could shadow it.
#   5. Verify: the installed binary must answer -V with the estate
#      header and the full-lane Signature claim (Pure eBPF builtin) -
#      an installed binary that cannot identify itself is not
#      installed, it is stranded.
#
# Run WITHOUT sudo (a root build corrupts target/ ownership); sudo is
# escalated internally for the /usr/bin install step only.

set -euo pipefail

PROJECT_NAME="zyclanium"
REPO_URL="https://github.com/oxyzenQ-systems/zyclanium"
PIN_DIR="/sys/fs/bpf/${PROJECT_NAME}"

usage() {
	cat <<EOF
Usage: $0

  Fast setup for this machine: detect the CPU's x86-64 level (v3/v4),
  build the release-tier binary through its parity alias, install to
  /usr/bin/${PROJECT_NAME}, and verify the install answers -V with the
  estate header and the full-lane Signature claim.

  Takes no options - the install path is /usr/bin by law, not a flag.
  Run as your normal user; sudo is escalated internally for the
  /usr/bin install step only.

  Requires: rust (the pinned toolchain via rust-toolchain.toml), the
  musl rust-std target (added automatically), bpf-linker on PATH
  (the source-built eBPF lane; ./scripts/dev/bootstrap-ebpf.sh
  installs it), and a Linux on amd64 with the x86-64-v3 baseline or
  better (the build is fully static musl).

  Next steps after install: sudo zyclanium attach (doctor first is
  honest), zyclanium status, and ./scripts/package/uninstall.sh to
  leave.
EOF
}

while [[ $# -gt 0 ]]; do
	case "$1" in
	-h | --help)
		usage
		exit 0
		;;
	*)
		echo "error: unknown argument: $1 - this script takes no options" >&2
		usage
		exit 2
		;;
	esac
done

# 1. Platform gates: Linux, amd64, repo root, not root.
if [[ "$(uname -s)" != "Linux" ]]; then
	echo "error: $(uname -s) is not Linux - zyclanium is a Linux tool." >&2
	exit 1
fi
if [[ "$(uname -m)" != "x86_64" ]]; then
	echo "error: $(uname -m) is not amd64 - the release shapes are x86-64-v3/v4 only." >&2
	exit 1
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
if [[ ! -f "${REPO_ROOT}/Cargo.toml" || ! -f "${REPO_ROOT}/.cargo/config.toml" ]]; then
	echo "error: run this script from the zyclanium repo root (${SCRIPT_DIR} moved?)." >&2
	exit 1
fi

if [[ $EUID -eq 0 ]]; then
	echo "error: do not run this script with sudo." >&2
	echo "  the build step would run as root, corrupting target/ ownership." >&2
	echo "  Run: $0   (sudo is used internally only for /usr/bin)" >&2
	exit 1
fi

# 2. CPU detect: the x86-64 microarch level from /proc/cpuinfo flags.
flags="$(grep -m1 '^flags' /proc/cpuinfo)"
detect_level() {
	# v4 baseline: AVX-512 Foundation + BW + CD + DQ + VL.
	if [[ "$flags" =~ avx512f ]] && [[ "$flags" =~ avx512bw ]] &&
		[[ "$flags" =~ avx512cd ]] && [[ "$flags" =~ avx512dq ]] &&
		[[ "$flags" =~ avx512vl ]]; then
		echo "v4"
		return 0
	fi
	# v3 baseline: AVX2 + BMI2 + FMA (the load-bearing trio), plus
	# the rest of the level's required surface where present.
	if [[ "$flags" =~ avx2 ]] && [[ "$flags" =~ bmi2 ]] &&
		[[ "$flags" =~ fma ]] && [[ "$flags" =~ sse4_2 ]] &&
		[[ "$flags" =~ ssse3 ]] && [[ "$flags" =~ avx ]] &&
		[[ "$flags" =~ bmi1 ]] && [[ "$flags" =~ movbe ]]; then
		echo "v3"
		return 0
	fi
	return 1
}
LEVEL="$(detect_level)" || {
	echo "error: this core is below the x86-64-v3 baseline." >&2
	echo "  the release shapes are v3/v4 only - on a v1/v2 machine the" >&2
	echo "  binary itself would not carry the tier its name claims." >&2
	exit 1
}
echo ">> [1/4] CPU level detected: x86-64-${LEVEL}"

ALIAS="pro-linux-amd64-${LEVEL}-musl"

# The alias builds for the musl triple: its rust-std target must be
# installed (idempotent; see .cargo/config.toml - the v3 floor flags
# ride the target config, so every alias build carries them).
if ! rustup target list --installed 2>/dev/null | grep -q '^x86_64-unknown-linux-musl$'; then
	echo ">> Adding the musl rust-std target (rustup target add)"
	rustup target add x86_64-unknown-linux-musl
fi

# The source-built eBPF lane needs bpf-linker (the pinned version the
# build.rs demands) - fail fast with the named fix instead of letting
# a long compile die deep in build.rs.
if ! command -v bpf-linker >/dev/null 2>&1; then
	echo "error: bpf-linker is not on PATH - the source-built eBPF lane needs it." >&2
	echo "  one-command fix: ./scripts/dev/bootstrap-ebpf.sh" >&2
	exit 1
fi

# 3. Build: the release-tier alias (parity-gated against the matrix).
#    The alias carries --locked itself (.cargo/config.toml) - appending
#    it again dies with "the argument '--locked' cannot be used
#    multiple times" (the 2026-12-24 one-click crash).
echo ">> [2/4] Building the release tier: cargo ${ALIAS}"
cargo "${ALIAS}"
BINARY="target/x86_64-unknown-linux-musl/${ALIAS}/${PROJECT_NAME}"
if [[ ! -f "${BINARY}" ]]; then
	# The alias builds into target/x86_64-unknown-linux-musl/<profile>/;
	# fall back to a find so a profile rename upstream cannot strand
	# the installer.
	BINARY="$(find target/x86_64-unknown-linux-musl -name "${PROJECT_NAME}" -type f 2>/dev/null | head -1)"
fi
[[ -n "${BINARY}" && -f "${BINARY}" ]] || {
	echo "error: the alias build produced no binary where the profile law puts it." >&2
	exit 1
}

# 4. Install: one path (/usr/bin), no shadow.
echo ">> [3/4] Installing to /usr/bin/${PROJECT_NAME} (sudo for this step only)"
if [[ -f "${HOME}/.local/bin/${PROJECT_NAME}" ]]; then
	rm -f "${HOME}/.local/bin/${PROJECT_NAME}"
	echo "   removed the stale user-local copy (nothing shadows /usr/bin)"
fi
sudo install -Dm755 "${BINARY}" "/usr/bin/${PROJECT_NAME}"

# 5. Verify: the installed binary identifies itself (the zyntralium
#      installer template's own law, the estate shape): the -V first
#      line must be the estate header (name, colon, v-prefixed
#      version), and the Signature line must carry the full-lane
#      claim (Pure eBPF builtin) - the surface the lane stamp rides
#      since the -V estate layout landed. The sig verdict line
#      prints either way: the machine's own depth-matrix verdict is
#      always seen, never summarized away.
echo ">> [4/4] Verify"
V_OUT="$(/usr/bin/${PROJECT_NAME} -V)" || {
	echo "error: /usr/bin/${PROJECT_NAME} does not answer -V - the install is stranded." >&2
	exit 1
}
V_FIRST="$(printf '%s\n' "${V_OUT}" | head -n 1)"
if [[ "${V_FIRST}" != "${PROJECT_NAME}: v"* ]]; then
	echo "error: the installed binary does not answer -V with the ${PROJECT_NAME} estate header." >&2
	printf '   first line: %s\n' "${V_FIRST}" >&2
	echo "  a cross-built or truncated copy reads as a failure here - the install is refused." >&2
	exit 1
fi
echo "${V_OUT}" | head -3
echo "${V_OUT}" | grep -q "Signature: Pure eBPF builtin" || {
	echo "error: the installed binary does not carry the source-built eBPF lane." >&2
	echo "  an install that cannot name its own build is refused." >&2
	exit 1
}
# Informational (the family's always-seen law): the depth matrix's
# own verdict line for this binary - an unsigned dev tree honestly
# reads UNSIGNED (5/6, the missing GPG provenance link), a signed
# release build reads AUTHENTIC. Printed, never gated: the binary's
# own report is the evidence, the exit code belongs to the checks
# above.
SIG_VERDICT="$(/usr/bin/${PROJECT_NAME} sig 2>/dev/null | grep '^verdict: ' | head -1 || true)"
if [[ -n "${SIG_VERDICT}" ]]; then
	echo "   sig: ${SIG_VERDICT#verdict: }"
fi

cat <<EOF

>> Done. zyclanium is installed at /usr/bin/${PROJECT_NAME}.

Next steps (read-only monitor; attach needs root):
  sudo zyclanium attach        # pin the oQs-ZADC (doctor first is honest)
  zyclanium doctor             # kernel floor, BTF, bpffs, privileges - evidence-named
  zyclanium status             # pin state, event counter, loss certificate
  sudo ./scripts/package/uninstall.sh   # leave cleanly (pins swept first)

The kernel floor is 5.15 LTS: older kernels are refused, loudly, by
name - not best-effort.
EOF
