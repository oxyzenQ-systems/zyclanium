#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# ZYCLANIUM TRACKED-NAMES GATE
#
# The second wall behind .gitignore: no git-TRACKED file may carry a
# secret name or a junk name. .gitignore stops a careless `git add`;
# this seat stops the path around it - `git add -f`, a rename, a
# tool that writes into the tree - by failing the wholesale run on
# the tracked path itself, by name.
#
# What it refuses, on the basename or the directory:
#   secrets: .env, .env.* (.env.example excepted), .secret,
#            *.secret, secrets/, *.pem, *.key, id_rsa*, id_ed25519*
#   junk:    target/, *.o (the tracked object under ebpf-prebuilt/ is
#            the exception), *.profraw, *.gcda, *.gcno, core, core.N,
#            *.tmp, *.bak, *.orig, *.rej, *.swp, *.swo, *~,
#            .DS_Store, Thumbs.db, .idea/, .vscode/, the AI assistant
#            scratch (agent/, codex/, .claude/, tool-results/, ...), and the cache
#            and build trees of every toolchain: __pycache__/, *.pyc,
#            *.pyo, .mypy_cache/, .pytest_cache/, .ruff_cache/,
#            .hypothesis/, .tox/, .nox/, node_modules/, .cache/,
#            .direnv/, .eslintcache, *.tsbuildinfo, CMakeCache.txt,
#            CMakeFiles/, cmake-build-*/, compile_commands.json
# The two lists mirror .gitignore by design; a pattern added there
# joins here in the same change.
#
# --self-test tracks a secret name and a junk name with `git add -f`
# in two scratch repositories and demands a named refusal each time,
# and silence over a clean tree, so the gate is proven, not assumed.
#
# Usage:
#   bash scripts/gates/check-tracked-names.sh
#   bash scripts/gates/check-tracked-names.sh --self-test
set -euo pipefail
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_ROOT"

SCAN_PY="$(cat <<'PYEOF'
import re
import subprocess
import sys

SECRET = [re.compile(p) for p in (
    r"(^|/)\.env(\.[^/]*)?$", r"(^|/)\.secret$", r"\.secret$",
    r"^secrets/", r"\.pem$", r"\.key$",
    r"(^|/)id_rsa[^/]*$", r"(^|/)id_ed25519[^/]*$",
)]
JUNK = [re.compile(p) for p in (
    r"(^|/)__pycache__/", r"\.py[co]$", r"(^|/)target/", r"\.o$",
    r"\.(profraw|gcda|gcno)$", r"(^|/)core(\.[0-9]+)?$",
    r"\.(tmp|bak|orig|rej|swp|swo)$", r"~$",
    r"(^|/)\.DS_Store$", r"(^|/)Thumbs\.db$",
    r"(^|/)\.idea/", r"(^|/)\.vscode/",
    r"(^|/)(\.mypy_cache|\.pytest_cache|\.ruff_cache|\.hypothesis"
    r"|\.tox|\.nox|node_modules|\.cache|\.direnv)/",
    r"\.(eslintcache|tsbuildinfo)$", r"(^|/)CMakeFiles/",
    r"(^|/)CMakeCache\.txt$", r"(^|/)cmake-build-[^/]*/",
    r"(^|/)compile_commands\.json$",
    # the AI assistant scratch class, mirroring .gitignore
    r"(^|/)(agent|codex|skills|tool-results|upload|download)/",
    r"(^|/)worklog\.md$", r"(^|/)\.aider",
    r"(^|/)\.(auto-update|claude|codex|cursor|hypothesis)/",
    r"(^|/)\.eslintcache$",
)]


def allowed(path):
    # The lane the project tracks on purpose: the verified eBPF
    # object under its manifest, and the env template.
    return path.startswith("ebpf-prebuilt/") or path == ".env.example"


def scan_git_dir(git_dir):
    out = subprocess.run(
        ["git", "--git-dir", git_dir, "ls-files", "-z"],
        check=True, capture_output=True,
    ).stdout.split(b"\0")
    findings = []
    for raw in out:
        if not raw:
            continue
        path = raw.decode("utf-8", "surrogateescape")
        if allowed(path):
            continue
        for kind, rules in (("secret", SECRET), ("junk", JUNK)):
            if any(rule.search(path) for rule in rules):
                findings.append("  %s name tracked: %s" % (kind, path))
                break
    return findings


def main(git_dir):
    findings = scan_git_dir(git_dir)
    if findings:
        print("TRACKED-NAMES FAIL (%d finding(s)):" % len(findings))
        for finding in findings[:20]:
            print(finding)
        if len(findings) > 20:
            print("  ... and %d more" % (len(findings) - 20))
        print("  a secret or junk name never rides a commit; untrack it:")
        print("    git rm --cached <path>   (the .gitignore wall then owns it)")
        return 1
    print("OK: no secret or junk name is tracked")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else ".git"))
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
	# rehearse <expect:ok|fail> <name> <tracked relpath>: a scratch
	# repository holding exactly one file, force-added - the force-add
	# is the whole point, .gitignore would have stopped a plain add and
	# the tracked name must stop this one.
	rehearse() {
		local n=0 repo
		while [ -e "${tmp}/repo${n}" ]; do n=$((n + 1)); done
		repo="${tmp}/repo${n}"
		git init -q "$repo"
		mkdir -p "$repo/$(dirname "$3")"
		echo x >"$repo/$3"
		git -C "$repo" add -f "$3" >/dev/null 2>&1
		local got
		if scan "$repo/.git" >/dev/null 2>&1; then got=ok; else got=fail; fi
		if [ "${got}" = "$1" ]; then
			echo "  [PASS] $2"
			pass=$((pass + 1))
		else
			echo "  [FAIL] $2 (expected $1, got ${got})"
			fail=$((fail + 1))
		fi
	}
	rehearse fail "a force-added .env" ".env"
	rehearse fail "a force-added private key" "id_ed25519"
	rehearse fail "a force-added PEM" "host.pem"
	rehearse fail "a force-added python bytecode cache" "scripts/__pycache__/mod.cpython-312.pyc"
	rehearse fail "a force-added editor swap file" "src/swap.rs.swp"
	rehearse fail "a force-added build tree member" "target/debug/zyclanium"
	rehearse ok "the env template (.env.example)" ".env.example"
	rehearse ok "a plainly named source file" "src/main.rs"
	rehearse ok "the verified prebuilt eBPF object (the one allowed .o)" "ebpf-prebuilt/zyclanium-ebpf.o"
	rehearse fail "a stray object file outside ebpf-prebuilt/" "stray.o"
	# the secret in a directory: secrets/ is judged by its path
	rehearse fail "a secrets directory" "secrets/token.json"
	rehearse fail "an AI assistant working tree" "agent/transcript.jsonl"
	rehearse fail "a tool result dump" "tool-results/run.json"
	rehearse fail "a worklog" "worklog.md"
	rehearse fail "a cursor scratch directory" ".cursor/rules.mdc"
	rehearse ok "a dotfile that is project policy, not scratch" ".github/FUNDING.yml"
	# the tree under judgment: clean, and named when a junk name lands
	if scan >/dev/null 2>&1; then
		echo "  [PASS] this repository tracks no secret or junk name"
		pass=$((pass + 1))
	else
		echo "  [FAIL] this repository tracks a secret or junk name (see the lines above)"
		fail=$((fail + 1))
	fi
	echo "tracked-names self-test: ${pass} passed, ${fail} failed"
	[ "${fail}" -eq 0 ]
	;;
-h | --help)
	sed -n '/^# Usage:/,/^set -euo/p' "${BASH_SOURCE[0]}" | sed '$d' | sed 's/^# \{0,1\}//'
	;;
*)
	scan
	;;
esac
