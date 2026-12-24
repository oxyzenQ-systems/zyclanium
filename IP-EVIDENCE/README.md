<!-- SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ) -->
<!-- SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial -->

# IP-evidence

the provenance scaffolding. what exists today, honestly:

## present

- `GENESIS.md` - the provenance declaration (origin, authorship,
  lineage relationships, the M0a authorship statement)
- `GENESIS.md.sha256sum` - the SHA-256 sidecar, stamped in the
  same commit as the file it hashes
- `GENESIS.md.ots` - the opentimestamps receipt: submitted to the
  public calendars on 2026-12-24, PENDING Bitcoin confirmation at
  commit time (a confirmation typically lands within hours; the
  upgrade command is `ots upgrade GENESIS.md.ots`). NO
  Bitcoin-anchored verification is claimed until the upgraded
  receipt verifies with `ots verify GENESIS.md.ots`.
- `manifests/SHA256SUMS` - hashes of every file that exists at
  the M0a provenance commit (regenerated per provenance commit;
  only real files are hashed, never planned ones)

## pending (named, not fabricated)

- the master logo (`assets/zyclanium-original-logo-2026.png` and
  the `00-original-master/` design lineage): NOT supplied by the
  owner yet. no placeholder was generated, no fake logo was
  committed, and the README deliberately links nothing. when the
  owner supplies the art, `00-original-master/` through
  `05-source-files/` fill with the real design history.
- `01-design-iterations/`, `02-selected-master/`,
  `03-human-design-contributions/`, `04-prompts-and-decisions/`,
  `05-source-files/` - the design-history lanes, created when
  their material exists
- the timeline (`timeline.md`) starts at the M0a provenance
  commit and grows forward

## the law

only hash files that exist. never fabricate a checksum, a logo, a
receipt, or an audit. a pending marker is honest; an invented
artifact is not.
