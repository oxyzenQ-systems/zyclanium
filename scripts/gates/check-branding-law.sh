#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# BRANDING LAW CHECK (night-focus-1)
#
# docs/BRANDING.md is the brand contract; the code constants are the
# truth. This gate holds the doc's palette rows against the code so
# the two can never drift:
#   1. the brand color law: #A855F7 named as the brand, matching
#      BRAND_RGB in src/output/mod.rs
#   2. the 8 locked palettes: every (name, accent) pair in
#      src/theme/mod.rs appears in the doc, and the default is named
#      (the brand mark oQs keeps its capital Q - the name-case
#      law's brand exception)
#   3. the 5 locked frameworks: every framework name in
#      src/theme/mod.rs appears in the doc, and the default is named
#   4. the semantic tiers: every RGB triple the output layer carries
#      appears in the doc's semantic table
#   4b. the one-paint law (the owner's one-default-forever decision):
#      the shipped output layer and color engine carry no 256-color
#      cube index and no 16-color classic slot literal (the test
#      fixtures that prove the refusal live inside the test module
#      and are not shipped code), and the doc states the law
#   5. the lowercase law: the doc names the gate that holds it
#
# A drift in either direction (the code gains a palette, the doc
# loses a row, an accent changes) fails here by name.

set -euo pipefail
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_ROOT"

python3 - <<'PYEOF'
import re
import sys
from pathlib import Path

failures = []


def fail(msg):
    failures.append(msg)


doc = Path("docs/BRANDING.md")
if not doc.is_file():
    print("branding-law: FAIL - docs/BRANDING.md is missing")
    sys.exit(1)
text = doc.read_text(encoding="utf-8")

# 1. the brand color law
output = Path("src/output/mod.rs").read_text(encoding="utf-8")
m = re.search(r"const BRAND_RGB: \(u8, u8, u8\) = \((\d+), (\d+), (\d+)\);", output)
assert m, "BRAND_RGB not found in src/output/mod.rs"
rgb = tuple(int(x) for x in m.groups())
hex_form = "#{:02x}{:02x}{:02x}".format(*rgb).upper()
if f"`{hex_form}`" not in text:
    fail(f"the brand color {hex_form} (BRAND_RGB {rgb}) is not in the doc")

# 4. the semantic tiers (the RGB triple per tier)
tier_names = {
    "BRAND": "brand purple",
    "OK": "status green",
    "ERROR": "error red",
    "WARN": "warning yellow",
    "GREY": "calm grey",
}
for const, label in tier_names.items():
    m = re.search(
        rf"const {const}_RGB: \(u8, u8, u8\) = \((\d+), (\d+), (\d+)\);", output
    )
    assert m, f"{const}_RGB not found"
    triple = "{},{},{}".format(*m.groups())
    row = next((line for line in text.splitlines() if f"| {label} |" in line), "")
    if not row:
        fail(f"the semantic tier row '{label}' is missing")
        continue
    if triple not in row:
        fail(f"{label}: the doc row carries '{row.split('|')[2].strip()}', the code carries {triple}")
# 4b. the one-paint law: no shallower rung in the shipped code
for source in (Path("src/output/mod.rs"), Path("src/theme/colors.rs")):
    # The shipped code is everything before the test module (the
    # cfg(test) constants at the top of the output layer are the
    # consistency test's own source-of-truth reads, not a cut point).
    shipped = source.read_text(encoding="utf-8").split("#[cfg(test)]\nmod tests")[0]
    if "38;5;" in shipped:
        fail(f"{source} carries a 256-color cube index literal (the one-paint law)")
    if re.search(r'"\\x1b\[(1;)?[39]\dm"', shipped):
        fail(f"{source} carries a 16-color classic slot literal (the one-paint law)")
if "ONE PAINT, FOREVER" not in text:
    fail("the doc does not state the one-paint law (ONE PAINT, FOREVER)")

# 2. the 8 locked palettes (the brand mark oQs carries its capital
#    Q - the name-case law's brand exception, so the row regex
#    admits a capital Q inside the lowercase-name shape)
theme = Path("src/theme/mod.rs").read_text(encoding="utf-8")
palettes = re.findall(
    r'Palette \{\s*name: "([a-z][a-zQ-]+)",\s*accent: "(#[0-9a-f]{6})",\s*vibe: "([^"]+)",',
    theme,
)
assert palettes, "no palettes parsed from src/theme/mod.rs"
for name, accent, _vibe in palettes:
    if f"`{name}`" not in text:
        fail(f"the palette {name} is not named in the doc")
    elif accent not in text:
        fail(f"the palette {name} carries accent {accent} in the code but the doc does not")
if len(palettes) != 8:
    fail(f"the code carries {len(palettes)} palettes, the law says 8")
default_palette = re.search(r'pub const DEFAULT_PALETTE: &str = "([a-z][a-zQ-]+)";', theme)
assert default_palette, "DEFAULT_PALETTE not found"
if f"`{default_palette.group(1)}` (default)" not in text:
    fail(f"the default palette {default_palette.group(1)} is not marked in the doc")

# 3. the 5 locked frameworks (oQs-cosmic carries the hyphen; the
#    class admits it)
frameworks = re.findall(r'Framework \{\s*name: "([a-z][a-z0-9Q-]+)",\s*layout: "', theme)
assert frameworks, "no frameworks parsed from src/theme/mod.rs"
for name in frameworks:
    if f"`{name}`" not in text:
        fail(f"the framework {name} is not named in the doc")
if len(frameworks) != 5:
    fail(f"the code carries {len(frameworks)} frameworks, the law says 5")
default_framework = re.search(r'pub const DEFAULT_FRAMEWORK: &str = "([a-z][a-zQ-]+)";', theme)
assert default_framework, "DEFAULT_FRAMEWORK not found"
if f"`{default_framework.group(1)}` (default)" not in text:
    fail(f"the default framework {default_framework.group(1)} is not marked in the doc")

# 5. the lowercase law
if "check-name-case.py" not in text:
    fail("the lowercase-law section does not name its gate (check-name-case.py)")

if failures:
    for f in failures:
        print(f"branding-law: FAIL - {f}")
    sys.exit(1)
print(
    f"branding-law: ok - the brand color, {len(tier_names)} semantic tiers, "
    f"{len(palettes)} palettes and {len(frameworks)} frameworks match the code"
)
PYEOF
