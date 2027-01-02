<!--
  SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
  SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
-->

# signature assets

The provenance contract for everything under `assets/`: what each
file is, how it was produced, and how to verify it. Every tracked
asset carries three checksum records at the tree root of this
directory - `signature.sha512sum`, `signature.shake256` (SHAKE256,
64-byte output), and `signature.b3sum` - one line per file, using the
same `hash  path` shape the checksum tools emit.

## the estate (2027 logo upgrade)

| asset | what it is | how it was produced |
|---|---|---|
| `zyclanium-original-logo-2027.png` | the official 2027 logo, 1254x1254 RGBA, rounded-square treatment baked in | owner-supplied 1254x1254 RGB artwork with the 68 px rounded-rectangle alpha mask from [tools.md](tools.md); source RGB pixels are preserved and the four corners are transparent |
| `zyclanium-original-logo-2027.png.asc` | detached GPG signature over the 2027 logo | owner-signed locally on 2027-01-02 with signing subkey `825D1B98FC8233A21FDF33266CB3A1E31A796990`; verified Good against the pinned armored key with `gpg --verify assets/zyclanium-original-logo-2027.png.asc assets/zyclanium-original-logo-2027.png` |
| `gpg/maintainer-9877FF11433117A3.asc` | the maintainer's armored public key (the release-verification key) | owner-supplied; pinned by `gpg/pinned-maintainer-fpr.txt` and enforced by `scripts/gates/check-signature-assets.sh` |
| `gpg/pinned-maintainer-fpr.txt` | the 40-uppercase-hex primary fingerprint pin | owner-supplied |
| `zyclanium-theme-oQs.png` | the oQs theme capture, 1100x736 RGB (the probe session's own screen: the oQs framework header, the depth-rail tree, the footer's `theme oQs` stamp) | rendered from the pty-capture battery's byte stream (night-cybermaster-4, 2026-12-30): the real session loop on the battery's synthetic estate (one root, 150 named children) with the host gauges from the real /proc sampler, the color rung on for the pass (a one-line variant of `run_probe`, reverted after - the tracked probe stays mono for byte determinism), 100x32 cells rasterized at 11x23 px per cell with the cells' own 24-bit SGR, the box glyphs stroked to connect cell to cell, and the neutral #0d0d11 background (the engine paints foreground only - the terminal owns the background). The recipe is [tools.md](tools.md)'s theme-capture section |

The checksum records pin all five tracked assets above, one line
each, with `assets/`-prefixed paths. They verify from the repo
root, never from inside the directory they live in.

## logo signature status

The previous logo's detached `.asc` file was removed with that logo.
The current 2027 logo's detached signature is tracked, and verified
against the pinned key as described in the estate table.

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
  such art has been supplied. The closest surface zyclanium carries
  today is the rendered theme capture above - a capture of the
  real TUI, a different class from the sibling's artwork. A missing
  asset is a named row here, never a fabricated file.

The 2027 logo revision and its verified signature are recorded above
and in [IP-EVIDENCE/logo-lineage.md](../IP-EVIDENCE/logo-lineage.md).
Historical design lineage materials remain pending where they have
not been supplied; no files or provenance are fabricated.
