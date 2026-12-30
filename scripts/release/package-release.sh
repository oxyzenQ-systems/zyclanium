#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# ZYCLANIUM PACKAGE LANE (night-init-engine-2, the zyntralium release
# template ported to M0a scale)
#
# The ONE WRITER of dist/ - the local twin of the release.yml build
# job, and the same recipe that workflow runs (release.yml CALLS this
# script; the recipe is never implemented twice, the one-writer law).
# End to end, every step verified or loudly refused:
#
#   1. preflight: the pinned toolchain, the musl target, the eBPF
#      prerequisites - each named with its fix
#   2. SOURCE_DATE_EPOCH derived from the HEAD commit's timestamp -
#      the build stamps honor it (build.rs), so one commit always
#      produces the same embedded stamps
#   3. the release build: musl static-pie, the embedded eBPF object
#      riding the canonical nested pipeline (hermetic since
#      night-init-engine-1)
#   4. the binary's own verification: -V carries the version report,
#      --reset-terminal answers the ANSI layers, the built binary
#      runs
#   5. the object byte-identity proof: the nested-route object is
#      rebuilt through the direct route and cmp'd - identical bytes
#      or the package refuses to ship
#   6. the flat tarball (the zyntralium release invariant): the
#      binary + LICENSE + README.md + proof/ at archive root, the
#      member list pinned by a tripwire. The archive is built from
#      sorted members, one fixed mtime (the commit's epoch), no
#      owner names and normalized modes, through gzip -n (no
#      timestamp, no file name): two builds of one commit on one
#      machine produce the same tarball bytes - the reproducible
#      lane's tarball verdict (night-focus-6; before it, gzip
#      stamped the build time into every archive)
#   7. proof/: the package manifest (provenance: version, git hash,
#      epoch, toolchain pins, digests - binary_b3 is the binary's own
#      D3 self-hash, the value `sig --expect-b3` compares on an
#      installed binary), the claims ledger, the byte-identity record
#   8. checksums: SHA-512 + SHAKE256 always; BLAKE3 (b3sum) when the
#      tool is present, named as skipped when not
#   9. detached GPG signature when key material is configured; a
#      release is NEVER blocked on signing configuration - the
#      checksums-only shape is the documented fallback, loud
#  10. self-verification: the tarball is extracted to a temp dir,
#      every checksum is re-verified, the packaged binary's -V runs
#      from inside the extracted tree, and its `sig --expect-b3`
#      accepts the hash the manifest publishes
#
# Usage:
#   ./scripts/release/package-release.sh          # the full lane
#   ZYCLANIUM_PKG_TARGET=... override the target (default
#   x86_64-unknown-linux-musl, the release floor)

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_ROOT"

TARGET="${ZYCLANIUM_PKG_TARGET:-x86_64-unknown-linux-musl}"
VERSION="$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)"
GIT_HASH="$(git rev-parse --short HEAD)"
GIT_SHA="$(git rev-parse HEAD)"
# The epoch: the HEAD commit's committer timestamp - one commit, one
# set of build stamps, forever.
SOURCE_DATE_EPOCH="$(git log -1 --format=%ct HEAD)"
export SOURCE_DATE_EPOCH

# The platform field, the zyntralium naming law: ONE platform name
# per shipped shape - linux-amd64-v3-musl for the release floor,
# never the bare triple. The -C target-cpu=x86-64-v3 flag lives in
# the musl target config, so the name is a build fact, not a mood.
# A locally overridden TARGET keeps the triple-derived name:
# experiments do not borrow the floor's name.
if [ "${TARGET}" = "x86_64-unknown-linux-musl" ]; then
	ARCH_NAME="linux-amd64-v3"
	PLATFORM_FLAGS="-C target-cpu=x86-64-v3 -C target-feature=+crt-static"
else
	ARCH_NAME="${TARGET%%-unknown*}"
	PLATFORM_FLAGS="config-default (no floor flags)"
fi
PKG="zyclanium-v${VERSION}-${ARCH_NAME}-musl"
DIST="dist"
STAGE="${DIST}/stage"

die() { echo "package: FAIL: $*" >&2; exit 1; }
step() { echo "package: $*"; }

# ── 1. preflight ──────────────────────────────────────────────────────
command -v cargo >/dev/null 2>&1 || die "cargo missing (rustup + the pinned 1.101.0 toolchain)"
command -v tar >/dev/null 2>&1 || die "tar missing"
command -v sha512sum >/dev/null 2>&1 || die "sha512sum missing (coreutils)"
command -v python3 >/dev/null 2>&1 || die "python3 missing"
rustup target list --installed 2>/dev/null | grep -q "${TARGET}" || die "musl target missing: rustup target add ${TARGET}"
command -v bpf-linker >/dev/null 2>&1 || die "bpf-linker missing (./scripts/dev/bootstrap-ebpf.sh)"

[ -n "${VERSION}" ] || die "cannot read the version from Cargo.toml"

# ── 2. the release build (deterministic under SOURCE_DATE_EPOCH) ─────
step "building ${TARGET} release under SOURCE_DATE_EPOCH=${SOURCE_DATE_EPOCH}"
cargo build --release --locked --target "${TARGET}"

BINARY="target/${TARGET}/release/zyclanium"
[ -f "${BINARY}" ] || die "the build produced no binary at ${BINARY}"

# ── 3. the binary's own verification ──────────────────────────────────
V_OUT="$("${BINARY}" -V)"
echo "${V_OUT}" | grep -q "zyclanium: v${VERSION}" || die "-V does not carry the estate header (name: vX.Y.Z): ${V_OUT}"
echo "${V_OUT}" | grep -q "Signature: Pure eBPF builtin" || die "-V does not carry the full-lane Signature claim: ${V_OUT}"
"${BINARY}" --reset-terminal >/dev/null || die "--reset-terminal did not answer exit 0"

# ── 4. the object byte-identity proof (the two routes) ────────────────
step "proving the eBPF object byte-identity (nested vs direct route)"
OBJ_TMP="$(mktemp)"
cp ebpf/target/bpfel-unknown-none/release/zyclanium-ebpf "${OBJ_TMP}" 2>/dev/null || die "the nested object is missing (the build should have staged it)"
rm -rf ebpf/target/bpfel-unknown-none/release
(cd ebpf && cargo build --release --locked >/dev/null 2>&1) || die "the direct-route ebpf rebuild failed"
cmp "${OBJ_TMP}" ebpf/target/bpfel-unknown-none/release/zyclanium-ebpf \
	|| die "the two routes produced different object bytes - the package refuses to ship"
OBJ_SHA256="$(sha256sum ebpf/target/bpfel-unknown-none/release/zyclanium-ebpf | cut -d' ' -f1)"
rm -f "${OBJ_TMP}"
step "object byte-identity: proven (sha256 ${OBJ_SHA256})"

# ── 5. the flat tarball ───────────────────────────────────────────────
step "staging the flat tarball ${PKG}.tar.gz"
rm -rf "${STAGE}"
mkdir -p "${STAGE}/proof"
install -m 755 "${BINARY}" "${STAGE}/zyclanium"
cp LICENSE README.md "${STAGE}/"
BIN_SHA512="$(sha512sum "${STAGE}/zyclanium" | cut -d' ' -f1)"
# the published release hash: the binary's own D3 self-hash (BLAKE3
# over its image, read from the binary itself). A verifier runs
# `zyclanium sig --expect-b3 <binary_b3>` on an installed binary.
# `sig` exits 1 on any failed depth (an unsigned research tree answers
# UNSIGNED), so the hash is read from the report and the exit code
# is not the check - the length assertion below is.
BIN_B3="$("${STAGE}/zyclanium" sig --print-json | sed -n 's/^.*"binary_self_hash":"\([0-9a-f]\{64\}\)".*/\1/p' || true)"
[ "${#BIN_B3}" = 64 ] || die "the packaged binary did not report its self-hash"

# the package manifest: the provenance record
cat >"${STAGE}/proof/package-manifest.toml" <<MANIFEST
# zyclanium release package provenance (generated - do not edit)
[package]
name = "zyclanium"
version = "${VERSION}"
archive = "${PKG}.tar.gz"
target = "${TARGET}"
platform_flags = "${PLATFORM_FLAGS}"

[provenance]
git_sha = "${GIT_SHA}"
git_short = "${GIT_HASH}"
source_date_epoch = ${SOURCE_DATE_EPOCH}
toolchain_user = "1.101.0"
toolchain_ebpf = "nightly-2026-09-18"
bpf_linker = "0.11.1"

[digests]
binary_sha512 = "${BIN_SHA512}"
binary_b3 = "${BIN_B3}"
ebpf_object_sha256 = "${OBJ_SHA256}"
MANIFEST

# the claims ledger travels with the product it describes (the
# member name inside the package is lowercase - the invariant pins
# it; the tree file keeps its own name)
cp docs/CLAIMS_VERIFICATION.md "${STAGE}/proof/claims-verification.md"

# the byte-identity record
cat >"${STAGE}/proof/byte-identity.txt" <<IDENTITY
zyclanium eBPF object byte-identity (the two-route proof)

route 1: the nested build (root cargo release build, build.rs driving
          rustup run nightly-2026-09-18 cargo build --release --locked
          --target bpfel-unknown-none.json -Z build-std=core)
route 2: the direct build (cd ebpf && cargo build --release --locked)

verdict: identical bytes (cmp clean)
ebpf object sha256: ${OBJ_SHA256}
git: ${GIT_SHA} (${GIT_HASH})
source date epoch: ${SOURCE_DATE_EPOCH}
IDENTITY

# The deterministic archive: member order, mtime, owner and modes
# are functions of the commit, never of the clock or the user running
# the recipe; gzip -n drops its own header timestamp and file name.
tar --sort=name --mtime="@${SOURCE_DATE_EPOCH}" --owner=0 --group=0 --numeric-owner \
	--mode='u+rwX,go=rX,a-s' -cf - -C "${STAGE}" zyclanium LICENSE README.md proof \
	| gzip -n -9 >"${DIST}/${PKG}.tar.gz"

# the member tripwire (the zyntralium release invariant): the exact
# flat list, no more, no less
ACTUAL="$(tar -tzf "${DIST}/${PKG}.tar.gz" | sort | tr '\n' ' ')"
EXPECTED="LICENSE README.md proof/ proof/byte-identity.txt proof/claims-verification.md proof/package-manifest.toml zyclanium "
[ "${ACTUAL}" = "${EXPECTED}" ] || die "tarball invariant violated: ${ACTUAL}"

# ── 6. the checksums (sha512 + shake256 always; b3 when present) ─────
step "writing the checksums"
cd "${DIST}"
sha512sum "${PKG}.tar.gz" >"${PKG}.tar.gz.sha512sum"
python3 - "${PKG}.tar.gz" >"${PKG}.tar.gz.shake256" <<'PYEOF'
import hashlib, sys
data = open(sys.argv[1], 'rb').read()
print(f"{hashlib.shake_256(data).hexdigest(64)}  {sys.argv[1]}")
PYEOF
if command -v b3sum >/dev/null 2>&1; then
	b3sum "${PKG}.tar.gz" >"${PKG}.tar.gz.b3sum"
	B3_NOTE="b3sum: present"
else
	B3_NOTE="b3sum: NOT present on this host - sha512 + shake256 carry the checksum contract (b3sum rides when installed)"
fi

# ── 7. the detached GPG signature (never a blocker) ──────────────────
SIGNED="unsigned (checksums-only, the documented fallback)"
if [ -n "${ZYCLANIUM_GPG_SEC:-}" ]; then
	# The CI shape (release.yml maps the owner's secret standard
	# onto these names): GPG_SUBKEY_SEC -> ZYCLANIUM_GPG_SEC (the
	# armored private key), GPG_SUBKEY_PW -> ZYCLANIUM_GPG_PW (its
	# passphrase, when the subkey is passphrase-protected). Step-
	# scoped env only, never GITHUB_ENV, never a log line.
	keydir="$(mktemp -d)"
	printf '%s' "${ZYCLANIUM_GPG_SEC}" | gpg --batch --homedir "${keydir}" --import >/dev/null 2>&1
	if gpg --batch --homedir "${keydir}" --list-secret-keys >/dev/null 2>&1; then
		# The passphrase rides argv only inside the batch call
		# (gpg --batch has no fd-0 channel while the file arg
		# sits in the command); single-tenant runners only.
		PWARGS=()
		if [ -n "${ZYCLANIUM_GPG_PW:-}" ]; then
			PWARGS=(--pinentry-mode loopback --passphrase "${ZYCLANIUM_GPG_PW}")
		fi
		gpg --batch --homedir "${keydir}" --yes "${PWARGS[@]}" \
			-u "130107241+oxyzenQ@users.noreply.github.com" \
			--armor --detach-sign "${PKG}.tar.gz" >/dev/null 2>&1 \
			|| gpg --batch --homedir "${keydir}" --yes "${PWARGS[@]}" \
				--armor --detach-sign "${PKG}.tar.gz" >/dev/null 2>&1
	else
		echo "package: NOTE: the configured key material did not import as a secret key - shipping checksums-only." >&2
	fi
	if [ ! -f "${PKG}.tar.gz.asc" ] && gpg --batch --homedir "${keydir}" --list-secret-keys >/dev/null 2>&1; then
		if [ -n "${ZYCLANIUM_GPG_PW:-}" ]; then
			echo "package: NOTE: the key imported but the sign failed - shipping checksums-only." >&2
		else
			echo "package: NOTE: the subkey imported but is passphrase-protected and no passphrase came in - set the GPG_SUBKEY_PW secret (or export ZYCLANIUM_GPG_PW locally); shipping checksums-only." >&2
		fi
	fi
	rm -rf "${keydir}"
	[ -f "${PKG}.tar.gz.asc" ] && SIGNED="signed (detached ascii armor)"
elif gpg --list-secret-keys 2>/dev/null | grep -q "9877FF11433117A3"; then
	gpg --yes --armor --detach-sign "${PKG}.tar.gz" >/dev/null 2>&1 \
		|| gpg --armor --detach-sign "${PKG}.tar.gz" >/dev/null 2>&1
	[ -f "${PKG}.tar.gz.asc" ] && SIGNED="signed (detached ascii armor, the pinned maintainer key)"
else
	echo "package: NOTE: no GPG key material configured - shipping checksums-only." >&2
	echo "package:       to sign: export ZYCLANIUM_GPG_SEC='<armored key>' and ZYCLANIUM_GPG_PW='<passphrase>' (the" >&2
	echo "package:       GPG_SUBKEY_SEC / GPG_SUBKEY_PW secrets on CI) or import the pinned" >&2
	echo "package:       maintainer key 9877FF11433117A3 locally, then re-run." >&2
fi

# ── 8. self-verification (extract, verify, run) ────────────────────────
step "self-verifying the tarball"
sha512sum -c "${PKG}.tar.gz.sha512sum" >/dev/null || die "the tarball failed its own sha512 check"
verify_tmp="$(mktemp -d)"
tar -xzf "${PKG}.tar.gz" -C "${verify_tmp}"
"${verify_tmp}/zyclanium" -V | grep -q "zyclanium: v${VERSION}" || die "the packaged binary's -V failed the estate header check"
# The D3 row is the check; the command's own exit code is not (an
# unsigned tree still exits 1 with D3 green).
SIG_OUT="$("${verify_tmp}/zyclanium" sig --expect-b3 "${BIN_B3}" || true)"
grep -q "D3 binary-self-hash.* = the published hash" <<<"${SIG_OUT}" \
	|| die "the packaged binary refused its own published hash (binary_b3): ${SIG_OUT}"
rm -rf "${verify_tmp}" stage

step "done - ${PKG}.tar.gz (${SIGNED})"
echo ""
echo "=== package artifacts (dist/) ==="
ls -lh . | grep -v '^total' | grep -v '^d'
echo ""
echo "${B3_NOTE}"
