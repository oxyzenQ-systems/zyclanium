#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# ZYCLANIUM LANGUAGE DISCIPLINE CHECK
#
# Owner rule: the repository is English-only - comments, docs, script
# text, and string literals alike (chat may be mixed-language;
# committed artifacts never are). The emoji sweep
# (scripts/gates/check-emoji.sh) already blocks emoji-class codepoints;
# this gate closes the two leak paths that sweep cannot see:
#
#   1. Non-Latin scripts (CJK ideographs, kana, Hangul, Cyrillic,
#      Greek, Arabic, Hebrew, Thai, Devanagari, fullwidth forms, the
#      zero-width joiner) in any text file. Intentional Unicode
#      coverage data self-declares with a marker comment - no
#      hardcoded allowlist in this script, the exemption lives with
#      the file it exempts:
#
#        // NON_LATIN_FIXTURE: <one-line justification>   (rs)
#        # NON_LATIN_FIXTURE: <one-line justification>    (sh/py)
#
#   2. Indonesian vocabulary - the real-world leak vector: the owner
#      works in mixed-language chat, and a directive quoted verbatim
#      into a comment or doc is exactly how non-English lands in an
#      otherwise English tree. This tree carried three such leaks
#      before the gate existed (night-cybermaster-11: the skin and the
#      bones of the theme axes, and the sizing law's motto). The word
#      set is informal register, case-sensitive, word-bounded, and
#      curated for zero false positives on this repository's English:
#      words colliding with English usage or metric names (gini the
#      Gini coefficient, label, trims the verb trim-paths uses, two-
#      letter particles like di/ke) are deliberately excluded. No marker
#      exempts this check - fixtures are CJK/Cyrillic, never
#      Indonesian prose.
#
# Excluded from both checks: the build and binary trees (target/,
# assets/, dist/, node_modules/, __pycache__/ - a .pyc embeds its
# source's UTF-8 string constants and would re-flag them as prose),
# *.lock, *.png, the tracked eBPF object and its sidecars (*.o,
# *.ots, *.asc), LICENSE (the AGPL text itself), CHANGELOG.md (a
# frozen historical record - archive content is never rewritten), and
# this script itself (the word set below would match its own detector
# definition). Commit messages follow the same English-only rule but
# are not tree content at gate time - the commit-msg hook and review
# own that surface.
#
# Usage:
#   scripts/gates/check-language.sh                # the tracked tree
#   scripts/gates/check-language.sh --self-test    # the planted-leak matrix
#
# Output: one line per finding (kind, file:line, snippet), capped at
# 20 with an overflow count; a summary line; exit 0 clean / exit 1
# on any finding.
set -euo pipefail
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_ROOT"

SCAN_PY="$(cat <<'PYEOF'
import os
import re
import subprocess
import sys

# Non-Latin script codepoint ranges - coverage, not enumeration (the
# same philosophy as the emoji sweep: block the classes that matter).
NON_LATIN_RANGES = (
    (0x0370, 0x03FF),  # Greek (incl. Coptic)
    (0x0400, 0x04FF),  # Cyrillic
    (0x0530, 0x058F),  # Armenian
    (0x0590, 0x05FF),  # Hebrew
    (0x0600, 0x06FF),  # Arabic
    (0x0900, 0x097F),  # Devanagari
    (0x0E00, 0x0E7F),  # Thai
    (0x1100, 0x11FF),  # Hangul Jamo
    (0x1780, 0x17FF),  # Khmer
    (0x3040, 0x30FF),  # Hiragana + Katakana
    (0x3400, 0x4DBF),  # CJK Extension A
    (0x4E00, 0x9FFF),  # CJK Unified Ideographs
    (0xAC00, 0xD7AF),  # Hangul Syllables
    (0xF900, 0xFAFF),  # CJK Compatibility Ideographs
    (0xFB50, 0xFDFF),  # Arabic Presentation Forms-A
    (0xFE70, 0xFEFF),  # Arabic Presentation Forms-B
    (0xFF01, 0xFF9F),  # Fullwidth forms + halfwidth kana
    (0x200D, 0x200D),  # Zero-Width Joiner
)
# Indonesian informal register, case-sensitive and word-bounded. Every
# entry is verified absent from the current tree and disjoint from
# English technical vocabulary, so a hit is a true positive.
INDONESIAN_WORDS = (
    "absurb", "adalah", "aduh", "aja", "ampun", "anjay", "anjir",
    "anjrit", "apa", "astaga", "banget", "banyak", "batasnya",
    "belom", "bener", "beneran", "bgt", "bikin", "blm", "bnyk",
    "bodoh", "bre", "buset", "butuh", "capek", "cepet", "coba",
    "cobain", "cok", "cpt", "cuma", "cuy", "dan", "dapet", "deh",
    "dgn", "digunakan", "dikit", "dipake", "dong", "dulu", "emang",
    "emg", "elo", "elu", "ga", "gampang", "gausa", "gapapa",
    "gara2", "gatel", "gila", "gimana", "gni", "gk", "gmn",
    "goblok", "gpp", "gtu", "gua", "gue", "gw", "harusnya", "hanya",
    "hilang", "ilang", "jg", "jgn", "juga", "kalo", "kalau",
    "kami", "kamu", "karena", "kayak", "kayaknya", "kecepatan",
    "kepake", "kek", "keren", "klo", "koneksi", "krn", "kulit",
    "lambat", "langsung", "lho", "makasi", "makasih", "masalah",
    "mati", "memang", "mantap", "merupakan", "naga", "ngak",
    "nganggo", "nggak", "nih", "njir", "nyari", "nyoba", "nyesel",
    "pakai", "pake", "perlu", "pun", "punya", "ribet", "santai",
    "saya", "sialan", "sih", "simpel", "skrip", "smua",
    "solusi", "sudah", "sdh", "sepertinya", "serius", "sumpah",
    "supaya", "susah", "tahu", "tapi", "terus", "tolol", "tlong",
    "tolong", "trus", "tuh", "tulang", "udah", "udh",
    "usah", "utk", "versi", "waduh", "wkwk", "woy", "ya",
    "yaudah", "ydh", "yg",
)
INDONESIAN_RE = re.compile(r"\b(?:" + "|".join(INDONESIAN_WORDS) + r")\b")
SKIP_DIRS = {
    ".git",
    "target",
    "assets",
    "dist",
    "node_modules",
    "__pycache__",  # compiled bytecode embeds source string constants
}
SKIP_NAMES = {
    "LICENSE",  # the AGPL text itself
    "CHANGELOG.md",  # frozen historical record
    "check-language.sh",  # this detector's own word set
}
SKIP_SUFFIXES = (".lock", ".png", ".o", ".ots", ".asc")
MARKER = "NON_LATIN_FIXTURE:"


def is_non_latin(cp):
    return any(lo <= cp <= hi for lo, hi in NON_LATIN_RANGES)


def scan_file(path):
    if os.path.basename(path) in SKIP_NAMES or path.endswith(SKIP_SUFFIXES):
        return []
    try:
        with open(path, "rb") as fh:
            raw = fh.read()
    except OSError:
        return []  # unreadable or vanished mid-walk: nothing to judge
    try:
        text = raw.decode("utf-8")
    except UnicodeDecodeError:
        return []  # binary or undecodable: not language content
    exempt = MARKER in text
    findings = []
    for lineno, line in enumerate(text.splitlines(), 1):
        if any(is_non_latin(ord(ch)) for ch in line) and not exempt:
            findings.append(
                "  non-Latin script: %s:%d: %s" % (path, lineno, line.strip()[:80])
            )
        word = INDONESIAN_RE.search(line)
        if word:
            findings.append(
                "  Indonesian (%s): %s:%d: %s"
                % (word.group(0), path, lineno, line.strip()[:80])
            )
    return findings


def tracked_paths():
    out = subprocess.run(
        ["git", "ls-files", "-z"], check=True, capture_output=True
    ).stdout
    paths = []
    for raw in out.split(b"\0"):
        if not raw:
            continue
        path = raw.decode("utf-8", "surrogateescape")
        parts = path.split("/")
        if any(part in SKIP_DIRS for part in parts):
            continue
        paths.append(path)
    return paths


def main(argv):
    paths = argv or tracked_paths()
    findings = []
    for path in paths:
        findings.extend(scan_file(path))
    for line in findings[:20]:
        print(line)
    if len(findings) > 20:
        print("  ... and %d more finding(s) not listed" % (len(findings) - 20))
    print(
        "language gate: %d file(s) checked, %d finding(s)"
        % (len(paths), len(findings))
    )
    return 1 if findings else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
PYEOF
)"

scan() {
	python3 -c "${SCAN_PY}" "$@"
}

case "${1:-}" in
--self-test)
	pass=0 fail=0
	tmp="$(mktemp -d)"
	trap 'rm -rf "$tmp"' EXIT
	probe() { # probe <expect:hit|clean> <name> <bytes>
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
	probe hit "CJK ideograph in prose" 'the width of \xe4\xb8\xad is two cells'
	probe hit "Cyrillic in prose" 'mixed \xd0\xbf\xd1\x80\xd0\xb8\xd0\xb2\xd0\xb5\xd1\x82 text'
	probe hit "Hangul syllable in prose" 'korean \xed\x95\x9c text'
	probe hit "zero-width joiner in prose" 'joined\xe2\x80\x8dtext'
	probe hit "Indonesian word in a comment" '# kulit naga: the palette'
	probe hit "Indonesian word in a doc sentence" 'the engine naga tahu batasnya here'
	probe hit "Indonesian particle (dan) as a word" 'one dan two'
	probe clean "plain English" 'the maps are sized from the machine'
	probe clean "English that collides with the register (trims, label, gini)" 'crate trims paths; the gini label holds'
	probe clean "house-style punctuation (em dash, ellipsis, bullet, arrow)" 'a \xe2\x80\x94 b \xe2\x80\xa6 \xe2\x80\xa2 \xe2\x86\x92 ok'
	probe clean "latin-1 accent in prose" 'caf\xc3\xa9 cr\xc3\xa8me'
	probe clean "CJK behind the fixture marker" "// NON_LATIN_FIXTURE: width fixture\nassert_eq!(char_width('\xe4\xb8\xad'), 2);"
	probe hit "Indonesian word is never shielded by the marker" "// NON_LATIN_FIXTURE: width fixture\n# kulit naga here"
	probe clean "binary content is not judged" '\xff\xfe\x00binary'
	echo "language self-test: ${pass} passed, ${fail} failed"
	[ "${fail}" -eq 0 ]
	;;
-h | --help)
	sed -n '/^# Usage:/,/^set -euo/p' "${BASH_SOURCE[0]}" | sed '$d' | sed 's/^# \{0,1\}//'
	;;
*)
	scan
	;;
esac
