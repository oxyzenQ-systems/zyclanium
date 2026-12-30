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

## the estate (as of the 2026-12-30 theme-capture pass)

| asset | what it is | how it was produced |
|---|---|---|
| `zyclanium-original-logo-2026.png` | the LTS-locked official logo, 1254x1254 RGBA, rounded-square treatment baked in | the owner-supplied LTS peak masterclass master (2026-12-30, 1254x1254 RGB, sha256 `4820d6d9e98658cc56dc92eb666b7148ad3f970410808180773f51333fb0e995`, not tracked) with the sandbox recipe of [tools.md](tools.md) applied: RGB channels untouched, a binary 68 px rounded-rectangle alpha mask; verified at the pass - RGB identical to the master on every pixel, 3784 transparent corner pixels carrying no artwork, and the documented recipe reproduces the tracked bytes byte for byte |
| `zyclanium-original-logo-2026.png.asc` | the detached GPG signature over the refreshed logo, cut by the owner on nightpc (2026-12-30) | signing subkey `825D1B98FC8233A21FDF33266CB3A1E31A796990` of the pinned key; verified Good against the pinned armored key over the 2026-12-30 logo bytes (`gpg --verify assets/zyclanium-original-logo-2026.png.asc assets/zyclanium-original-logo-2026.png`) |
| `gpg/maintainer-9877FF11433117A3.asc` | the maintainer's armored public key (the release-verification key) | owner-supplied; pinned by `gpg/pinned-maintainer-fpr.txt` and enforced by `scripts/gates/check-signature-assets.sh` |
| `gpg/pinned-maintainer-fpr.txt` | the 40-uppercase-hex primary fingerprint pin | owner-supplied |
| `zyclanium-theme-oQs.png` | the oQs theme capture, 1100x736 RGB (the probe session's own screen: the oQs framework header, the depth-rail tree, the footer's `theme oQs` stamp) | rendered from the pty-capture battery's byte stream (night-cybermaster-4, 2026-12-30): the real session loop on the battery's synthetic estate (one root, 150 named children) with the host gauges from the real /proc sampler, the color rung on for the pass (a one-line variant of `run_probe`, reverted after - the tracked probe stays mono for byte determinism), 100x32 cells rasterized at 11x23 px per cell with the cells' own 24-bit SGR, the box glyphs stroked to connect cell to cell, and the neutral #0d0d11 background (the engine paints foreground only - the terminal owns the background). The recipe is [tools.md](tools.md)'s theme-capture section |

The checksum records pin all five binary assets above, one line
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
  such art has been supplied. The closest surface zyclanium carries
  today is the rendered theme capture above - a capture of the
  real TUI, a different class from the sibling's artwork. A missing
  asset is a named row here, never a fabricated file.

The 2026-12-30 logo revision and its owner-cut detached signature
are recorded in the estate table above. The superseded 2026-12-27
revision is recorded in [IP-EVIDENCE/logo-lineage.md](../IP-EVIDENCE/logo-lineage.md).
Historical design lineage materials remain pending where they have
not been supplied; no files or provenance are fabricated.
