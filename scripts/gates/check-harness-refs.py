#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# PLATFORM: UNIX-only (Linux). zyclanium is a Linux-only tool.
#
# HARNESS REFERENCE CHECK
#
# The proofs and fuzz harnesses reach the code they protect through
# #[path] includes of real source files (the same-bytes law; the
# fuzz-includes gate pins the wiring). Nothing in the commit-time
# path compiles those harnesses, so a source item that is removed
# or renamed leaves the harnesses calling a function that no longer
# exists - the CI lanes turn red two pushes after the break.
# This gate closes that gap without a nightly build:
#
#   every `<module>::<item>` a harness file references, where
#   `<module>` is an included module of that harness, must name an
#   item the included file declares `pub`.
#
# The root may be overridden with HARNESS_CHECK_ROOT (used to prove
# the gate on a fixture tree).

import os
import re
import sys

ROOT = os.environ.get("HARNESS_CHECK_ROOT") or os.path.dirname(
    os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
)

INCLUDE = re.compile(r'#\[path\s*=\s*"([^"]+)"\]\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*;')
PUB_ITEM = r"^\s*pub(?:\([^)]*\))?\s+(?:const|fn|struct|enum|mod|type|static|trait)\s+{item}\b"

# A harness unit: its own source files, and the includes read from them.
UNITS = [
    ("proofs", ["proofs/src"]),
    (
        "fuzz",
        [
            f"fuzz/fuzz_targets/{f}"
            for f in sorted(os.listdir(os.path.join(ROOT, "fuzz/fuzz_targets")))
            if f.endswith(".rs")
        ],
    ),
]


def read(rel):
    with open(os.path.join(ROOT, rel), encoding="utf-8") as handle:
        return handle.read()


def strip_comments(text):
    text = re.sub(r"/\*.*?\*/", "", text, flags=re.S)
    return "\n".join(line.split("//", 1)[0] for line in text.split("\n"))


def source_files(directory):
    out = []
    for base, _, names in os.walk(os.path.join(ROOT, directory)):
        for name in sorted(names):
            if name.endswith(".rs"):
                out.append(os.path.relpath(os.path.join(base, name), ROOT))
    return sorted(out)


bad = 0
checked = 0
for unit, dirs in UNITS:
    files = [
        f for d in dirs for f in (source_files(d) if os.path.isdir(os.path.join(ROOT, d)) else [d])
    ]
    files = [f for f in files if os.path.isfile(os.path.join(ROOT, f))]
    modules = {}
    for f in files:
        base_dir = os.path.dirname(f)
        for path, name in INCLUDE.findall(read(f)):
            resolved = os.path.normpath(os.path.join(base_dir, path))
            modules[name] = resolved
    for f in files:
        code = strip_comments(read(f))
        for match in re.finditer(r"\b(\w+)::(\w+)", code):
            module, item = match.group(1), match.group(2)
            if module not in modules:
                continue
            checked += 1
            included = strip_comments(read(modules[module]))
            if not re.search(PUB_ITEM.format(item=re.escape(item)), included, flags=re.M):
                print(
                    f"harness-refs: {f} calls {module}::{item}, which the included "
                    f"file {modules[module]} does not declare pub"
                )
                bad += 1

if checked == 0:
    print("harness-refs: no harness reference found - the gate scanned nothing")
    sys.exit(1)
if bad:
    print(f"harness-refs: FAIL - {bad} dangling reference(s)")
    sys.exit(1)
print(f"harness-refs: ok - {checked} harness references name pub items of their included files")
