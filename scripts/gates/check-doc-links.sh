#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# DOC LINK CHECK (night-focus-1)
#
# Every relative Markdown link in the tracked docs must resolve to a
# tracked file (http(s)/mailto targets are left to their owners; the
# external URL check is not this gate's job). A doc that points at a
# file that was renamed or never existed fails here by name - the
# registry (docs/README.md) and the cross-doc links cannot rot
# silently.

set -euo pipefail
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_ROOT"

python3 - <<'PYEOF'
import os
import re
import subprocess
import sys
from pathlib import Path

tracked = set(
    subprocess.run(
        ["git", "ls-files", "-z"], capture_output=True
    ).stdout.decode().split("\0")
)
docs = sorted(p for p in tracked if p.endswith(".md"))
failures = []
checked = 0
pattern = re.compile(r"\[[^\]]*\]\(([^)]+)\)")

for rel in docs:
    if rel.startswith("docs/audits/"):
        continue
    base = Path(rel).parent
    for target in pattern.findall(Path(rel).read_text(encoding="utf-8")):
        if target.startswith(("http://", "https://", "mailto:", "#")):
            continue
        path = target.split("#")[0]
        if not path:
            continue
        checked += 1
        # normalize ../ segments, then hold the target against the tree:
        # a tracked file, or a tracked directory (a vault index link)
        resolved = os.path.normpath((base / path).as_posix())
        if resolved in tracked:
            continue
        if any(t.startswith(resolved + "/") for t in tracked):
            continue
        failures.append(f"{rel}: the link target {target} is not a tracked file")

if failures:
    for f in failures:
        print(f"doc-links: FAIL - {f}")
    sys.exit(1)
print(f"doc-links: ok - {checked} relative links across {len(docs)} docs resolve")
PYEOF
