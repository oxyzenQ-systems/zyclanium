<!-- SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ) -->
<!-- SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial -->

# verify release (the package lane)

the package lane exists now (night-init-engine-2, the zyntralium
release template at M0a scale): the one-writer recipe is
`./scripts/release/package-release.sh` - the same script the
release workflow calls (one recipe, never two implementations) -
and it ships its own proof with every artifact. this document is
what a verifier does with the artifact.

## the package's own verification (inside the lane)

the lane proves, before the tarball may exist:
- the binary answers `-V` (the version report, the source-built
  lane) and `--reset-terminal` (exit 0)
- the eBPF object is byte-identical between the nested route and
  the direct route (two builds, cmp clean, the sha256 recorded in
  proof/package-manifest.toml) - and the object carries no host
  path, so the same source builds the same bytes on another
  machine (the integration suite refuses a surviving host path)
- the tarball member list is the pinned flat inventory (the
  tripwire: the binary, LICENSE, README.md, proof/ - nothing
  else)
- the extracted binary runs `-V` from inside a fresh extraction,
  the tarball passes its own sha512 check, and the extracted binary
  answers `sig --expect-b3 <binary_b3>` with the D3 row passing -
  the packaged image is the bytes the manifest hashes

## the verification recipe (when a release exists)

1. fetch the release artifact, its `.sha512sum`, and (when the
   signing secret is configured) the `.asc` detached signature
2. `sha512sum -c zyclanium-vX.Y.Z-linux-amd64-v3-musl.tar.gz.sha512sum`
3. when the `.asc` is present, verify it against
   assets/gpg/maintainer-9877FF11433117A3.asc (fingerprint pinned
   in pinned-maintainer-fpr.txt); when it is absent the release
   shipped checksums-only (the documented fallback, never a
   silent skip - the release notes say so)
4. extract; read proof/package-manifest.toml: the git sha, the
   source date epoch, the toolchain pins, the binary sha512, the
   binary's BLAKE3 self-hash (`binary_b3`), the ebpf object sha256 -
   every field must match the release notes
5. run the binary: `-V` must report the exact version, the canonical
   build label, the `Signature: Pure eBPF builtin — ...` line, a
   `Depth-matrix: ... status=verified` line (fingerprint
   fp=7e9ff677aac06508), and a build hash that matches the
   manifest; `sig` must answer `SIGNATURE: AUTHENTIC (6/6 depths
   verified)` when the build commit carries the pinned maintainer
   signature
5b. the published-hash witness, on the installed binary: it hashes
   its own image and compares it against the hash the release
   published, so a rebuilt or patched binary is refused by name:
   `b3=$(sed -n 's/^binary_b3 = "\(.*\)"$/\1/p' proof/package-manifest.toml)`
   then `zyclanium sig --expect-b3 "$b3"` - the D3 row must read
   `b3:... = the published hash`; `SIGNATURE: TAMPERED (D3
   binary-self-hash ...)` (exit 1) means the running file is not the
   published build. Without `--expect-b3` the row only reports the
   fingerprint, which matches `b3sum $(command -v zyclanium)`
6. `doctor` on your host: every verdict must be evidence-named
7. attach/stream/detach on a test host: the lifecycle must be
   idempotent and the sweep clean

## the reproducibility contract

the eBPF object's byte-identity between the two build routes is
PROVEN by every package run (and by the reproducible CI lane's
cmp); the full-binary reproducibility (two independent end-to-end
builds producing identical tarball bytes) is still pending - the
tarball embeds gzip timestamps today. until that lands, no
release notes may claim full-binary reproducibility; the object
claim is claimable now and rides CLAIMS_VERIFICATION.md as
verified.
