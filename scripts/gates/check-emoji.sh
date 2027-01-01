#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# EMOJI SWEEP
#
# Owner rule: no emoji-class codepoints in ANY tracked text file.
# The detector is python3 stdlib (the runtime every other gate here
# rides), NOT `LC_ALL=C grep -P`: GNU grep compiles PCRE2 in the C
# locale as an 8-bit matcher, where `\x{1F300}` fails to compile
# ("character code point value in \x{} or \o{} is too large") - and a
# regex that cannot compile finds nothing, silently, with stderr
# discarded. That was this gate's shape until a planted emoji sailed
# through it (night-cybermaster-10): one had ridden a test fixture
# undetected. --self-test plants one codepoint of every banned class
# into scratch files and demands a hit each time, and silence over
# the house style, so the gate is proven, not assumed.
#
# The classes and the allowlist are the zyntralium sweep's (the
# estate's one emoji law): the astral emoji blocks, misc symbols and
# dingbats, misc technical, misc symbols and arrows, both variation
# selectors and the zero-width joiner fail; the typographic house
# style never does - prose arrows (U+2190..U+21FF), box drawing and
# geometric shapes (U+2500..U+25FF), the dashes, the ellipsis, the
# bullet and the math operators sit outside every fail block, so the
# allowlist needs no carve-out. A commit message is held to a
# stricter class by its own gate (check-commit-gate.sh refuses arrows
# there); this gate governs the files.
#
# Skipped: LICENSE (the AGPL text itself), the lockfiles, and the
# binary assets (.png, the tracked eBPF object, the OpenTimestamps
# and signature sidecars) - data, never prose.
#
# Usage:
#   bash scripts/gates/check-emoji.sh              # the tree sweep
#   bash scripts/gates/check-emoji.sh --self-test  # the planted-emoji matrix
set -euo pipefail
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_ROOT"

SCAN_PY="$(cat <<'PYEOF'
import os
import subprocess
import sys

# Emoji-class codepoint ranges (enough coverage for the sweep; the
# goal is to block emoji, not to enumerate every Unicode symbol).
RANGES = (
    (0x1F000, 0x1FFFF, "astral emoji (regional indicator flags included)"),
    (0x2600, 0x27BF, "misc symbols and dingbats"),
    (0x2300, 0x23FF, "misc technical (clocks, media controls, key caps)"),
    (0x2B00, 0x2BFF, "misc symbols and arrows (stars, thick arrows)"),
    (0xFE0F, 0xFE0F, "variation selector-16 (emoji presentation)"),
    (0xFE0E, 0xFE0E, "variation selector-15 (text presentation)"),
    (0x200D, 0x200D, "zero-width joiner (emoji composition)"),
)
SKIP_NAMES = {os.path.normpath("LICENSE")}
SKIP_SUFFIXES = (".lock", ".png", ".o", ".ots", ".asc")


def classify(cp):
    for lo, hi, name in RANGES:
        if lo <= cp <= hi:
            return name
    return None


def scan_file(path):
    if path in SKIP_NAMES or path.endswith(SKIP_SUFFIXES):
        return []
    try:
        with open(path, "rb") as fh:
            raw = fh.read()
    except OSError:
        return []  # unreadable or vanished mid-walk: nothing to judge
    try:
        text = raw.decode("utf-8")
    except UnicodeDecodeError:
        return []  # binary content: not a text file the law governs
    findings = []
    for lineno, line in enumerate(text.splitlines(), 1):
        for ch in line:
            kind = classify(ord(ch))
            if kind:
                findings.append((lineno, ch, kind))
    return findings


def main(argv):
    if argv:
        paths = argv
    else:
        out = subprocess.run(
            ["git", "ls-files", "-z"], check=True, capture_output=True
        ).stdout
        paths = [p.decode("utf-8", "surrogateescape") for p in out.split(b"\0") if p]
    hits = 0
    files = 0
    for path in paths:
        files += 1
        for lineno, ch, kind in scan_file(path):
            hits += 1
            if hits <= 20:
                print(
                    "emoji sweep hit: %s:%d U+%04X (%s)"
                    % (path, lineno, ord(ch), kind)
                )
    if hits > 20:
        print("  ... and %d more hit(s) not listed" % (hits - 20))
    if hits:
        print("emoji check: %d hit(s) across %d file(s)" % (hits, files))
        return 1
    print("emoji check: ok (%d file(s))" % files)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
PYEOF
)"

# scan [file...]: the paths given, or every tracked file when none
# is named. Prints one line per offending codepoint, exits 1 on any.
scan() {
	python3 -c "${SCAN_PY}" "$@"
}

case "${1:-}" in
--self-test)
	pass=0 fail=0
	tmp="$(mktemp -d)"
	trap 'rm -rf "$tmp"' EXIT
	# one planted codepoint per class, at the end of an ASCII line
	# (the position where a column-blind detector is most apt to miss)
	plant() { # plant <expect:hit|clean> <name> <python-escaped text>
		printf '%b\n' "$3" >"${tmp}/probe.txt"
		if scan "${tmp}/probe.txt" >/dev/null 2>&1; then got=clean; else got=hit; fi
		if [ "${got}" = "$1" ]; then
			echo "  [PASS] $2"
			pass=$((pass + 1))
		else
			echo "  [FAIL] $2 (expected $1, got ${got})"
			fail=$((fail + 1))
		fi
	}
	plant hit "smiley (U+1F600)" 'plain ascii line \xf0\x9f\x98\x80'
	plant hit "check mark button (U+2705)" 'plain ascii line \xe2\x9c\x85'
	plant hit "stopwatch (U+23F1, misc technical)" 'plain ascii line \xe2\x8f\xb1'
	plant hit "glowing star (U+2B50, misc symbols and arrows)" 'plain ascii line \xe2\xad\x90'
	plant hit "variation selector-16 (U+FE0F)" 'plain ascii line \xef\xb8\x8f'
	plant hit "variation selector-15 (U+FE0E)" 'plain ascii line \xef\xb8\x8e'
	plant hit "zero-width joiner (U+200D)" 'plain ascii line \xe2\x80\x8d'
	plant clean "plain ascii line" 'plain ascii line, nothing planted'
	plant clean "prose arrow (U+2192, the house style)" 'old price \xe2\x86\x92 new price'
	plant clean "box drawing and geometric (U+2500, U+25B6)" '\xe2\x94\x80\xe2\x94\x81 \xe2\x96\xb6 play'
	plant clean "dashes, ellipsis, bullet, math, latin-1" 'caf\xc3\xa9 \xe2\x80\x94\xe2\x80\x93\xe2\x80\xa6 \xc2\xb7 \xe2\x80\xa2 \xc2\xb1 \xc3\x97 ok'
	plant clean "CJK ideograph (the language gate's class, not this one)" '\xe4\xb8\xad\xe6\x96\x87 width fixture'
	plant clean "musical symbol (U+1D11E, astral and not emoji)" '\xf0\x9d\x84\x9e non-bmp, not emoji'
	# the binary class: an invalid-utf8 file is never judged
	printf '\xff\xfe\x00binary' >"${tmp}/probe.txt"
	if scan "${tmp}/probe.txt" >/dev/null 2>&1; then
		echo "  [PASS] a binary file is not judged"
		pass=$((pass + 1))
	else
		echo "  [FAIL] a binary file was judged"
		fail=$((fail + 1))
	fi
	echo "emoji self-test: ${pass} passed, ${fail} failed"
	[ "${fail}" -eq 0 ]
	;;
-h | --help)
	sed -n '/^# Usage:/,/^set -euo/p' "${BASH_SOURCE[0]}" | sed '$d' | sed 's/^# \{0,1\}//'
	;;
*)
	scan
	;;
esac
