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
un-rounded master is no longer tracked. For the rounded-square
variant (68 px corner radius on the master size) - write the
composited result to a temporary name, then rename it over
`assets/zyclanium-original-logo-2026.png`, so the raw un-rounded
master never lingers as a second file. The recipe the sibling
estate executes (executed verbatim at zyntralium's 2026-11-28
logo pass):

```sh
magick raw-master.png \( -size 1254x1254 xc:none -fill white -draw 'roundrectangle 0,0 1253,1253 68,68' \) -alpha off -compose CopyOpacity -composite assets/zyclanium-logo-rounded.png
mv assets/zyclanium-logo-rounded.png assets/zyclanium-original-logo-2026.png
```

The 2026-12-24 pass (night-masterzen-2) ran the sandbox's PIL
equivalent of that composite (a rounded-rectangle alpha mask over
the owner-supplied master) because magick is not present there;
the recipe above stays the owner's local re-derivation tool. A
re-derivation with a different tool produces different bytes - the
signature records in [signature-assets.md](signature-assets.md)
must be refreshed after any re-derivation, and the logo's `.asc`
detached signature (pending the owner's hand) must be re-cut over
the new bytes.

## checksum refresh after any asset change

```sh
cd assets
sha512sum zyclanium-original-logo-2026.png gpg/maintainer-*.asc gpg/pinned-maintainer-fpr.txt > signature.sha512sum
for f in zyclanium-original-logo-2026.png gpg/maintainer-*.asc gpg/pinned-maintainer-fpr.txt; do
  echo "$(openssl dgst -shake256 -xoflen 64 "$f" | awk '{print $NF}')  $f"
done > signature.shake256
b3sum zyclanium-original-logo-2026.png gpg/maintainer-*.asc gpg/pinned-maintainer-fpr.txt > signature.b3sum
```

## for demo on terminal use this size

The README demo frames and the recorded terminal captures use an
alacritty window at 120 columns by 40 lines:

```sh
alacritty -o "window.dimensions.columns=120" -o "window.dimensions.lines=40"
```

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
