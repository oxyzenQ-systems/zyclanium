<!-- SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ) -->
<!-- SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial -->

# logo lineage

the official logo is one tracked file
(`assets/zyclanium-original-logo-2027.png`); every revision
overrides it in place, and the live checksum records live in
`assets/signature.sha512sum`, `assets/signature.shake256` and
`assets/signature.b3sum`. an override rewrites those records, so
this ledger keeps the proof of every superseded revision: the
hashes of bytes that no longer sit in the tree but stay retrievable
from git at the named anchor commit. the law of this directory
holds - a hash is written here only after it was computed from the
bytes at the anchor (`git show <anchor>:<path> | sha256sum`),
never from a plan.

## 2026-12-27 revision (superseded 2026-12-30)

the owner-supplied rounded logo (1254x1254 RGBA) and the owner-cut
detached signature over it. anchor: commit
`eedaf925d8c758204f00f9a103db7ba9c5bf72fab7fd9914511caa7ada2a3a9f`.

- `assets/zyclanium-original-logo-2026.png` (1538444 bytes)
  - sha256: `3bfe5d5eb93355f6293d10eaa6ab207409ea8762b90d72882404678e689f17d6`
  - sha512: `ad1767b959b889af388abec4f8fc6c1189f58146d35f028b804d441d361beeeb90b3416dafde1dc6f6bf290d34d0a2b2f72afefea456724cb1ea0bf0f1345b8f`
  - shake256 (64-byte output): `70064635cd1a302a133fbfe76431f8d17c7b223f9f122dc6c80111c3f276cc3fdaa11bf7fad2d5df363bd9ab9d095f77ae98f2c66c8a23ed83da4f5ad3bb01b1`
  - blake3: `0fce1e3788ac3873ef930bb88e7501a7c96bc7c98b9afee38a6b3c359839d1a7`
- `assets/zyclanium-original-logo-2026.png.asc` (265 bytes; the
  owner's detached signature over the logo bytes above, signing
  subkey `825D1B98FC8233A21FDF33266CB3A1E31A796990` of the pinned
  key, verified Good against the pinned armored key)
  - sha256: `3cf62ab97d959504b8c80f572c28401f5b26c633405857b75418fb12b6d955dc`
  - sha512: `46d9098fbcafbe8713fbf6617ff28ce9b453f43563cf1fbe598323478142a98408171e8fa83eeddb6d939f904b10b2efd157f2c77fc273f991599c1d2474aa91`
  - shake256 (64-byte output): `14da0e545de403f083cec9c94bad030445fb2c52e47e9f39ab52069f9c3f255e8e348b928963e01953d99817d327c8602072456955080ab9cabde636fa28e0fe`
  - blake3: `8b4dd29e739d5fe6f1014ff263cd13d021206f6994118ea0d32f35db0b9a0e16`

## 2026-12-30 revision (superseded 2027-01-02)

the LTS peak masterclass logo: the owner-supplied master
(1362814 bytes, 1254x1254 RGB, sha256
`4820d6d9e98658cc56dc92eb666b7148ad3f970410808180773f51333fb0e995`,
not tracked) with the rounded-square treatment of
`assets/tools.md` applied in the sandbox. the tracked bytes exist
in the tree (1411015 bytes, 1254x1254 RGBA, sha256
`59930870c186c6eb8c248ed0f35f6e062e5137b3f037f71355211747fb81ec71`),
so the live checksum records at that revision described them;
running the documented recipe over the master reproduced the
tracked file byte for byte (verified at that pass). the owner
re-cut the detached signature over those bytes on 2026-12-30
(commit `e4dd987`); it verified Good against the pinned armored key,
signing subkey `825D1B98FC8233A21FDF33266CB3A1E31A796990`. That
signature was removed from the current tree with the old logo; the
historical logo and signature remain retrievable from git.

## 2027-01-02 revision (current)

The owner-supplied 2027 artwork (1254x1254 RGB) with the 68 px
rounded-square treatment from `assets/tools.md` applied. The tracked
file is 1254x1254 RGBA, 1176113 bytes, sha256
`249e98e9ceb9278b1f945a2bf83130f6e41ea5dd7a03a2ffa22e8237c38847d6`.
The four corner pixels are transparent and the source RGB channels
are kept. The old logo signature was removed. The owner cut the new
detached signature locally on 2027-01-02 with signing subkey
`825D1B98FC8233A21FDF33266CB3A1E31A796990`; it verified Good
against the pinned armored key. The 265-byte signature has sha256
`f4a89cd2cc5b4e48399f839cd1a8b36ff96a3a5a6f7ab4ed0c8868241d4f7a4f`,
sha512
`cce3e3c451484ef75be72a22fadddde4c6062fc8fc60f2574dd8567378e9a0c6e859419214df4e5dead3b7ba39668f6a2c3b28405404238553eec9bcd2ee8ca4`,
shake256
`dcad01ce3fa7c22d707a45ff1e0348fce42fc35441100c00a04d329b4b45b00f85205db690fcaa32fa561460911aaab8608ecc0c37cb09dcd09e1165cf240e4e`,
and blake3 `78696e82f1ff60b28f1806d893f6a01b970b698892d0f00200340caca4fdabf6`.
The live SHA-512, SHAKE256, BLAKE3 and evidence-manifest records
cover the logo and its signature.
