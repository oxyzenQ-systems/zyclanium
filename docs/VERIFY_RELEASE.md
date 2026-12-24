<!-- SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ) -->
<!-- SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial -->

# verify release (the seed lane)

M0a ships no releases (the owner owns tags). this document is the
seed of the verification lane that the first release will use, so
the contract exists before the artifact does.

## the verification recipe (when a release exists)

1. fetch the release artifact and its detached signature
2. verify the signature against
   assets/gpg/maintainer-9877FF11433117A3.asc (fingerprint pinned
   in pinned-maintainer-fpr.txt)
3. verify the SHA-256 in the release notes
4. run the binary: `-V` must report the exact version, the
   architecture line `Architecture: oxyzenQ-77ADC`, and a build
   hash that matches the release notes
5. `doctor` on your host: every verdict must be evidence-named
6. attach/stream/detach on a test host: the lifecycle must be
   idempotent and the sweep clean

## the reproducibility contract (pending)

the release workflow will build under SOURCE_DATE_EPOCH and
publish the byte-identity proof pack (the build stamps already
honor SOURCE_DATE_EPOCH). until that pack exists and two
independent builds produce identical bytes, reproducibility is a
pending claim, listed in CLAIMS_VERIFICATION.md as pending, and
no release notes may claim it.
