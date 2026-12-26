#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# PLATFORM: UNIX-only (Linux). zyclanium is a Linux-only tool.
#
# NAME-CASE CHECK (the lowercase law, docs/RULES.md law 2)
#
# The project name is always lowercase `zyclanium` in every
# context: prose, titles, headings, code, CLI output, comments,
# commit subjects, file paths. The legal exception family: the
# identifier-attached form (ZYCLANIUM_ as an env-var prefix, a
# ZYCLANIUM-DISCLAIMER style marker) and banner comment lines
# opening with the all-caps name. Two proper identifiers keep
# their exact spelling, capitals included:
#   - `oxyzenQ-77ADC` (the owner's identifier), and
#   - `oQs` (the brand mark: the default palette AND the default
#     framework of the theme layer - its capital Q is the brand,
#     never a name-case violation; see docs/BRANDING.md).
#
# The checker is self-clean by construction: every all-caps form
# it could match on is built at runtime from the lowercase name,
# so this file carries no literal it would flag itself on.

from __future__ import annotations

import subprocess
import sys
from pathlib import Path

NAME = "zyclanium"
UPPER = NAME.upper()
# The capitalized form is built at runtime (self-clean discipline:
# this file must not carry a literal it would flag itself on).
CAPITALIZED = NAME[0].upper() + NAME[1:]

# The legal brand marks this gate explicitly ALLOWS: the scan
# targets only the project name's illegal casings, and these two
# identifiers are law, not findings (the owner's brand law). They
# are named here so an audit reads the allowance from the gate
# itself, not from memory.
BRAND_MARKS = ("oQs", "oxyzenQ-77ADC")

# Files that DEFINE the law (docs/RULES.md, the gate's own
# description) or TEST it (the info module's render tests) must be
# able to name the illegal forms. They carry the marker below and
# the scan skips them - a marked file is audited by reading it, not
# by this gate.
LAW_MARKER = "name-case-law: this file names the illegal forms"


def scan(path: Path) -> list[str]:
    problems = []
    text = path.read_text(errors="replace")
    if LAW_MARKER in text:
        return problems
    upper_prefix = UPPER + "_"
    upper_dash = UPPER + "-"
    for lineno, line in enumerate(text.splitlines(), 1):
        if CAPITALIZED in line or UPPER in line:
            # the legal exception family: identifier-attached
            # (env prefix / dash marker) or an all-caps banner line
            # (a comment line whose first word is the name in caps)
            if UPPER in line:
                rest = line.replace(upper_prefix, "").replace(upper_dash, "")
                if UPPER in rest:
                    stripped = line.lstrip("#/*> <!-")
                    if not stripped.startswith(UPPER):
                        problems.append(
                            f"{path}:{lineno}: non-identifier all-caps use: {line.strip()}"
                        )
            else:
                problems.append(f"{path}:{lineno}: capitalized form: {line.strip()}")
    return problems


def main() -> int:
    root = Path(__file__).resolve().parent.parent.parent
    files = (
        subprocess.run(["git", "ls-files", "-z"], cwd=root, capture_output=True)
        .stdout.decode()
        .split("\0")
    )
    problems = []
    for name in files:
        if not name or not any(
            name.endswith(ext) for ext in (".rs", ".py", ".sh", ".toml", ".yml", ".yaml", ".md")
        ):
            continue
        problems.extend(scan(root / name))
    if problems:
        for p in problems:
            print(p)
        print(f"name-case check: {len(problems)} violation(s)")
        return 1
    print("name-case check: ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())
