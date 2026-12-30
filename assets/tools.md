<!--
  SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
  SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
-->

# local tools

Local tooling notes for the repo's own assets - the commands the
owner runs by hand when an asset changes, written down so the next
asset pass does not re-derive them.

## rounded corners for the logo (assets/zyclanium-original-logo-2026.png)

The final logo tracks as `assets/zyclanium-original-logo-2026.png`
and ships 1254x1254 (RGBA; the corners carry the rounding, the
alpha channel IS the mask); the README renders it at width 260
from the raw github asset URL, never a direct repo path. The raw
un-rounded master is not tracked. For the rounded-square variant
(68 px corner radius on the master size) - write the composited
result to a temporary name, then rename it over
`assets/zyclanium-original-logo-2026.png`, so the raw un-rounded
master never lingers as a second file.

The owner's local recipe (ImageMagick; executed verbatim at
zyntralium's 2026-11-28 logo pass):

```sh
magick raw-master.png \( -size 1254x1254 xc:none -fill white -draw 'roundrectangle 0,0 1253,1253 68,68' \) -alpha off -compose CopyOpacity -composite assets/zyclanium-logo-rounded.png
mv assets/zyclanium-logo-rounded.png assets/zyclanium-original-logo-2026.png
```

The sandbox recipe (magick is not present there; Pillow is). It is
the PIL equivalent of the composite above: the master's RGB
channels ride untouched, the alpha channel is replaced by a binary
rounded-rectangle mask (no partial alpha, the same shape as the
owner's). A pixel is opaque when its center lies within 68.5
pixels of its corner's arc center; the half pixel beyond the
geometric radius is the closest match to the owner's ImageMagick
mask (measured against the 2026-12-27 logo: all but 40 of 1,572,516
pixels agree). Run from the repo root:

```sh
python3 - raw-master.png assets/zyclanium-logo-rounded.png <<'PY'
import math
import sys

from PIL import Image

master = Image.open(sys.argv[1]).convert("RGB")
w, h = master.size
r = 68  # the recipe's corner radius on the master size
mask = Image.new("L", (w, h), 0)
px = mask.load()
for y in range(h):
    dy = y + 0.5 - min(max(y + 0.5, r), h - r)
    half = math.sqrt((r + 0.5) ** 2 - dy * dy)
    x0 = max(0, math.ceil(r - half - 0.5))
    x1 = min(w - 1, math.floor(w - r + half - 0.5))
    for x in range(x0, x1 + 1):
        px[x, y] = 255
out = master.copy()
out.putalpha(mask)
out.save(sys.argv[2], optimize=True)
PY
mv assets/zyclanium-logo-rounded.png assets/zyclanium-original-logo-2026.png
```

A re-derivation with a different tool produces different bytes - the
signature records in [signature-assets.md](signature-assets.md)
must be refreshed after any re-derivation, and the logo's `.asc`
detached signature must be re-cut by the owner over the new bytes
(signing subkey `825D1B98FC8233A21FDF33266CB3A1E31A796990` of the
pinned key); verify the signature before recording it as verified.
Pass history: 2026-12-24 (night-masterzen-2, the first sandbox PIL
equivalent), 2026-12-27 (the owner supplied the rounded logo and
its detached signature, anchor commit `eedaf92`), 2026-12-30
(night-cafe-1, the LTS peak masterclass master over the sandbox
recipe above; the owner re-cut the detached signature over the new
bytes the same day). The
superseded revisions stay provable in
[IP-EVIDENCE/logo-lineage.md](../IP-EVIDENCE/logo-lineage.md).

## checksum refresh after any asset change

```sh
FILES="assets/zyclanium-original-logo-2026.png assets/zyclanium-original-logo-2026.png.asc assets/gpg/maintainer-*.asc assets/gpg/pinned-maintainer-fpr.txt"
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
