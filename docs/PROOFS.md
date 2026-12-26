<!--
  SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
  SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
-->

# the proofs lane

The decidable instruments for zyclanium's pure law surface
(night-focus-1, the zejtron night-datapath-1 / zyntralium
night-frontier-Z6 shape ported at the property tier). The record of
shapes and decisions lives where it is enforced:

- The package and its instruments (proptest, the pinned version, the
  SKIP verdicts for the heavier tiers and why): the
  [proofs/Cargo.toml](../proofs/Cargo.toml) header.
- The lane itself (the 4096-cases-per-law exhaustion, rootless, the
  15-minute ceiling, the check-name law): the
  [proofs.yml](../.github/workflows/proofs.yml) header.
- The same-bytes law: the cores compile into the proof crate from
  their real files via #[path] wirings (`proofs/src/lib.rs`) - the
  fuzz harnesses' include law, one directory over. A law the lane
  verifies is a law the binary runs.

The laws the lane holds, one paragraph each:

- **The comm sanitizer's display law** - nothing that can carry a
  terminal escape ever reaches the terminal lane: every escape
  primitive is a C0/C1 control (replaced by U+FFFD), every
  format/zero-width char (bidi controls, soft hyphen,
  interlinear marks) has display width 0 (also replaced), and the
  bytes decode as UTF-8 lossy - so a VALID printable non-ASCII
  name (CJK, Cyrillic, accented latin) renders as itself at its
  real width, while a lone invalid byte or a control byte becomes
  U+FFFD. The first NUL ends the string (the kernel buffer's
  garbage tail stays garbage). The law the proptest and the fuzz
  net pin is the width law: positive display width and no control
  bit, or the replacement mark.
- **The comm sanitizer's JSON law** - the value between its quotes
  never carries a raw metacharacter: every quote and backslash
  escaped, every control byte in its `\u` form. A hostile comm
  cannot break out of the JSON document.
- **The bounded parser's law** - `parse_bounded` is Ok exactly
  inside the range it names, refuses everything else by naming the
  flag, the value, and the range, and never parses junk.
- **The digest law** - the std-only BLAKE3 always yields 64
  deterministic lowercase hex characters and pins the b3sum 1.8.7
  reference vectors; this is the shape every provenance depth (the
  anchor, the self-hash, the object pin) writes.

Rootless by construction: the cores are pure functions - no root, no
network, no kernel surface. A red here is a real counterexample
with a shrunk witness.
