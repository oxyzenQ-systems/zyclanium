<!-- SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ) -->
<!-- SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial -->

# IP-evidence

the provenance scaffolding. what exists today, honestly:

## present

- `GENESIS.md` - the provenance declaration (origin, authorship,
  lineage relationships, the M0a authorship statement)
- `GENESIS.md.sha256sum` - the SHA-256 sidecar, stamped in the
  same commit as the file it hashes. STALE as of 2026-12-30: the
  file changed after the 2026-12-24 stamp (the architecture
  rename among the later edits), so the sidecar and the
  opentimestamps receipt cover the stamped bytes, not the current
  file (`sha256sum -c GENESIS.md.sha256sum` fails by design until
  the owner re-stamps the current file and refreshes the sidecar
  in the same commit - a pending item, never a fabricated match)
- `GENESIS.md.ots` - the opentimestamps receipt: submitted to the
  public calendars on 2026-12-24, PENDING Bitcoin confirmation at
  commit time (a confirmation typically lands within hours; the
  upgrade command is `ots upgrade GENESIS.md.ots`). NO
  Bitcoin-anchored verification is claimed until the upgraded
  receipt verifies with `ots verify GENESIS.md.ots`.
- `manifests/SHA256SUMS` - hashes of every file that exists at
  the M0a provenance commit (regenerated per provenance commit;
  only real files are hashed, never planned ones)
- `logo-lineage.md` - the logo lineage ledger: the hashes of every
  superseded official-logo revision and of its detached signature,
  each anchored to the commit that carries the bytes

## pending (named, not fabricated)

- the official logo is the 2026-12-30 LTS peak masterclass revision
  (owner-supplied master, the rounded-square treatment applied in
  the sandbox) and the owner re-cut its detached signature over
  those bytes on 2026-12-30; the signature verifies Good against
  the pinned armored key. The superseded 2026-12-27 revision stays
  provable in `logo-lineage.md`. The design lineage directories
  `00-original-master/` through `05-source-files/` remain pending
  until the owner supplies those source materials.
- `01-design-iterations/`, `02-selected-master/`,
  `03-human-design-contributions/`, `04-prompts-and-decisions/`,
  `05-source-files/` - the design-history lanes, created when
  their material exists
- the timeline (`timeline.md`) starts at the M0a provenance
  commit and grows forward

## the law

only hash files that exist. never fabricate a checksum, a logo, a
receipt, or an audit. a pending marker is honest; an invented
artifact is not. the lineage ledger extends the law to superseded
bytes: a hash rides it only for bytes retrievable from git at a
named anchor commit.
