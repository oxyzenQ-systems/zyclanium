<!--
  SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
  SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
-->

# local tools

Local tooling notes for the repo's own assets - the commands the
owner runs by hand when an asset changes, written down so the next
asset pass does not re-derive them.

## rounded corners for the logo (assets/zyclanium-original-logo-2027.png)

The official 2027 logo tracks as
`assets/zyclanium-original-logo-2027.png` at 1254x1254 RGBA. The
alpha channel is a binary rounded-rectangle mask with a 68 px corner
radius. Preserve the source RGB pixels; only replace alpha. Write to
a temporary file, then move it into the official path. Do not keep a
second raw master in the repository.

From the repo root, using the owner-supplied 1254x1254 PNG as the
input:

```sh
magick /path/to/zyclanium-new-2027.png \
  \( -size 1254x1254 xc:none -fill white \
     -draw 'roundrectangle 0,0 1253,1253 68,68' \) \
  -alpha off -compose CopyOpacity -composite \
  assets/zyclanium-logo-rounded-2027.png
mv assets/zyclanium-logo-rounded-2027.png assets/zyclanium-original-logo-2027.png
```

Refresh all checksum records after changing an asset. The detached
logo `.asc` is owner-signed separately and is not tracked until that
signature is available. Historical logo revisions stay documented in
[IP-EVIDENCE/logo-lineage.md](../IP-EVIDENCE/logo-lineage.md).

## checksum refresh after any asset change

```sh
FILES="assets/zyclanium-original-logo-2027.png assets/gpg/maintainer-*.asc assets/gpg/pinned-maintainer-fpr.txt assets/zyclanium-theme-oQs.png"
sha512sum $FILES > assets/signature.sha512sum
for f in $FILES; do
  echo "$(openssl dgst -shake256 -xoflen 64 "$f" | awk '{print $NF}')  $f"
done > assets/signature.shake256
b3sum $FILES > assets/signature.b3sum
```

Run from the repo root: the records carry `assets/`-prefixed paths,
so `sha512sum -c assets/signature.sha512sum` verifies from the repo
root (the 2026-12-24 refresh fixed the first-generation records,
which carried bare paths and only verified from inside `assets/`).

## for demo on terminal use this size

The README demo frames and the recorded terminal captures use an
alacritty window at 120 columns by 40 lines:

```sh
alacritty -o "window.dimensions.columns=120" -o "window.dimensions.lines=40"
```

## the theme capture (assets/zyclanium-theme-oQs.png)

The demo screenshot rides the pty-capture battery, not a window
screenshot. The probe's real session (the oQs framework, the oQs
palette) runs on the battery's synthetic estate - one root, 150
named children, stable between ticks - while the header's gauges
come from the real /proc sampler. The tracked probe renders mono
(the byte assertions stay deterministic); the capture pass ran the
one-line variant with `color: true` in `run_probe`
(src/tui/pty_capture/harness.rs) and reverted it after the pass -
the landed tree keeps mono.

The session ran at 100 columns by 32 rows; the raster is 11x23 px
per cell, exactly 1100x736. The captured byte stream is replayed
through a color-tracking VT and painted with Pillow: DejaVu Sans
Mono 18 px per glyph (the bold and oblique faces for the SGR 1 and
3 cells), the box glyphs the chrome draws (`─`, `├`) stroked
programmatically so the lines connect cell to cell the way a
terminal draws them, and the background filled with a neutral #0d0d11
(the engine paints foreground only, the terminal owns the
background). The asset's identity rides the three checksum records
and IP-EVIDENCE/manifests/SHA256SUMS (regenerate the manifest with
scripts/dev/generate-evidence-manifests.sh after any tree change).

<!-- ZYCLANIUM-DISCLAIMER -->
<!--
  Documentation Disclaimer — read before relying on any data point.

  This document may contain stale data, hardcoded counts, or outdated
  file paths and symbol names. Maintainers update source code but may
  forget to sync every doc — perfect sync across every .md file is a
  known maintenance burden with diminishing returns.

  Source code (`src/**/*.rs`, `ebpf/src/**/*.rs`) is the single source of
  truth. Always cross-check against the actual source files before
  relying on any specific number (target count, LOC, rate bound),
  file path, function name, or config key.

  If you find a discrepancy, please open a PR — the doc is wrong, not
  the source.
-->
