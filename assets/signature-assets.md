<!--
  SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
  SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
-->

# signature assets

The provenance contract for everything under `assets/`: what each
file is, how it was produced, and how to verify it. Every binary
asset carries three checksum records at the tree root of this
directory - `signature.sha512sum`, `signature.shake256` (SHAKE256,
64-byte output), and `signature.b3sum` - one line per file, the
same `hash  path` shape the checksum tools emit.

## the estate (as of the 2026-12-24 logo pass)

| asset | what it is | how it was produced |
|---|---|---|
| `zyclanium-original-logo-2026.png` | the LTS-locked official logo, 1254x1254 RGBA, the rounded-square treatment (68 px corner radius) baked in | the owner-supplied 1254x1254 master (night-masterzen-2, 2026-12-24), composited per [tools.md](tools.md); the raw un-rounded master is NOT tracked - it never lingers as a second file |
| `zyclanium-original-logo-2026.png.asc` | the detached GPG signature over the logo - the owner's hand, cut on their machine (nightpc, 2026-12-24) | the signing subkey `825D1B98FC8233A21FDF33266CB3A1E31A796990` of the pinned key; verified Good in the agent sandbox against the pinned armored key (`gpg --verify assets/zyclanium-original-logo-2026.png.asc assets/zyclanium-original-logo-2026.png`) |
| `gpg/maintainer-9877FF11433117A3.asc` | the maintainer's armored public key (the release-verification key) | owner-supplied; pinned by `gpg/pinned-maintainer-fpr.txt` and enforced by `scripts/gates/check-signature-assets.sh` |
| `gpg/pinned-maintainer-fpr.txt` | the 40-uppercase-hex primary fingerprint pin | owner-supplied |

The checksum records pin all four binary assets above, one line
each, `assets/`-prefixed paths - they verify from the repo root,
never from inside the directory they live in.

## verification (one command each, from the repo root)

```sh
sha512sum -c assets/signature.sha512sum
# shake256: openssl cannot batch-verify; per line:
#   openssl dgst -shake256 -xoflen 64 <file>   # compare to assets/signature.shake256
python3 -c "import blake3"                     # the b3sum records verify with the
                                               # blake3 tool of your choice
```

## named-pending (not fabricated)

- the eagle-eyes art variants the sibling estate carries are
  zyntralium-specific; no zyclanium equivalent exists because no
  such art has been supplied. A missing asset is a named row here,
  never a fabricated file.

The logo's `.asc` used to sit here - it landed with the owner's
2026-12-24 signing hand and moved into the estate table above.
Nothing is pending the owner's hand right now; the only open row
is an asset that was never supplied.
