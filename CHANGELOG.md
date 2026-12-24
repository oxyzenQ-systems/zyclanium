# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial

# changelog

all notable changes to zyclanium are documented here. the format
follows keep-a-changelog (https://keepachangelog.com); the versioning
is owner-owned (no agent bumps versions or tags).

## [Unreleased]

(the masterzen-1 sections live under [v1.0.0] - the landing is one
version, one tag, when the owner cuts it)

### fixed

- the eBPF maps now declare `pinning = LIBBPF_PIN_BY_NAME` in the
  shipped ELF: the plain constructors stamped `PinningType::None`, so
  aya never pinned the maps and every attach on every host refused at
  the verification door ("map exec_events did not land"). the aya-obj
  parse test now pins the contract over the shipped bytes
  (night-masterzen-2).
- the embedded eBPF object truly embeds: the loader read the build-time
  OUT_DIR path at runtime, so a binary only attached on the machine
  that compiled it; the object now rides inside the executable via
  include_bytes! and installs onto any host (night-masterzen-2).

### added

- the depth-matrix signature ladder (sig): six depths (runtime
  identity, embedded marker, anchor integrity, binary self-hash,
  object integrity, commit signature), the masked provenance layers
  with the BLAKE3 anchor, the D5 build-time GPG verification against
  the pinned maintainer key, the verdict classes (AUTHENTIC /
  UNSIGNED / TAMPERED), the estate -V report (build label, signature
  line, depth-matrix line, copyright holder materialized from the
  masked layers), and the runtime color tier (the capability ladder,
  the report banner, the verdict seats) - the zejtron/zyntralium
  lineage shape, bit to bit (night-masterzen-2).
- the canonical build label: the cargo aliases stamp
  ZYCLANIUM_BUILD = "local-pro-<alias>" so -V names the exact alias
  that produced the binary (the estate-wide build-label contract).


## [Released]

## [v1.0.0] - the M0a landing - pending tag

