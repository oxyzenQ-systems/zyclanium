<!-- SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ) -->
<!-- SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial -->

# IP-evidence

the provenance scaffolding. what exists today, honestly:

## present

- `GENESIS.md` - the provenance declaration (origin, authorship,
  lineage relationships, the M0a authorship statement)
- `GENESIS.md.sha256sum` - the SHA-256 sidecar, refreshed in
  the same commit as the receipt it belongs to. Re-stamped on
  2026-12-30 with the owner's authorization: the file had changed
  after the 2026-12-24 stamp (the architecture rename among the
  later edits). Re-stamped on 2027-01-01 (night-cleaning): the
  copyright range moved tree-wide to 2025-2027, so the sidecar,
  the live receipt and the file agree again
  (`sha256sum -c GENESIS.md.sha256sum` passes)
- `GENESIS.md.ots` - the opentimestamps receipt: the current
  file's digest submitted to four public calendar endpoints on
  2027-01-01 (a.pool.opentimestamps.org, b.pool.opentimestamps.org,
  a.pool.eternitywall.com, ots.btc.catallaxy.com; the receipt
  names the calendars behind them), PENDING Bitcoin confirmation
  at commit time (a confirmation typically lands within hours;
  the upgrade command is `ots upgrade GENESIS.md.ots`). NO
  Bitcoin-anchored verification is claimed until the upgraded
  receipt verifies with `ots verify GENESIS.md.ots`.
- `genesis-2026-12-24.md.ots` - the superseded receipt, kept as
  evidence: it covers the digest
  `caedbc65582f6539be8e4ee3db8636b50ed69be11f7302610ea6af693d9d0ab1`,
  the GENESIS.md bytes of the 2026-12-24 stamp, retrievable with
  `git show 6314c831a26678762fac9ba3eeb5a5188f14ad27fa03a2824f5f08c8b35849e8:GENESIS.md`
  (the last commit carrying them). It never matches the current
  file - it was never cut over those bytes.
- `genesis-2026-12-30.md.ots` - the superseded receipt, kept as
  evidence: it covers the digest
  `746ac73a3bb249ddd59f86aebc75c991077a6309e24a18b2c614346e0c0c2736`,
  the GENESIS.md bytes of the 2026-12-30 stamp, retrievable with
  `git show f4497c1f5a107378b8e9d4ea5753f758d0269ec465a1535de8e5efc021f41b51:GENESIS.md`
  (the last commit carrying them). It never matches the current
  file - it was never cut over those bytes.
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
