#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2027 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# GATE-KEEPERS: the wholesale non-code gates. Run before every
# commit (the commit-msg hook - .githooks/commit-msg, the
# commit-message law - self-installs on first run via
# core.hooksPath, and the commit-gate self-test proves it live in a
# throwaway repository). The named gates are pure stdlib; the linter seats
# (30-34) run the estate's external linters and skip gracefully
# when a tool is absent locally - the CI wholesale seat installs
# every pinned tool first (gate-keepers.yml), so a red CI means a
# real finding, never a missing binary.
#
# Sections (the map mirrors the run order below - one entry per
# gate, renumbered whenever a gate joins or moves):
#   1. SPDX license headers (scripts/gates/check-headers.sh)
#   2. File permissions 644/755 (check-permissions.sh)
#   3. Emoji sweep (check-emoji.sh: the tracked tree, then its
#      planted-emoji --self-test - the gate is proven, not assumed)
#   4. Language discipline (check-language.sh: non-Latin scripts and
#      Indonesian vocabulary in any tracked text file, the
#      NON_LATIN_FIXTURE marker the one exemption; its --self-test
#      plants both leak classes)
#   5. Tracked names (check-tracked-names.sh: the second wall behind
#      .gitignore - no tracked file carries a secret or junk name;
#      --self-test force-adds both classes in scratch repositories)
#   6. CI runtime caps (check-timeout-caps.py: every job capped,
#      none below the 5-minute floor, none above its ceiling, no
#      schedule on a test lane; --self-test over scratch workflows)
#   7. Dependency bans (check-dep-bans.sh)
#   8. Lowercase law (check-name-case.py)
#   9. Source-root law (check-src-root.sh)
#  10. File size caps (check-loc.sh)
#  11. Toolchain pin sync (check-rust-version-sync.sh: the stable
#      pin, the Cargo.toml rust-version floor - the minimum equals
#      the default - every workflow and manifest row; its
#      --self-test walks the verdict matrix over a throwaway tree)
#  12. Signature assets (check-signature-assets.sh)
#  13. Scripts LOC cap (check-scripts-loc.sh)
#  14. Release version parity (check-version-parity.sh)
#  15. README price echo (check-readme-prices.sh)
#  16. Actions pins (check-actions-pins.sh)
#  17. Fuzz include law (check-fuzz-includes.sh)
#  18. Prebuilt eBPF parity, the structural rows
#      (check-prebuilt-parity.sh; the BLAKE3 rows ride cargo test)
#  19. Branding law (check-branding-law.sh: docs/BRANDING.md's
#      palette rows pinned against the code constants)
#  20. Doc links (check-doc-links.sh: every relative Markdown link
#      resolves to a tracked file or directory)
#  21. Scale claims (check-scale-claims.sh: every README headline
#      number carries its design-target/tested qualifier - the
#      anti-gimmick gate)
#  22. Harness references (check-harness-refs.py: every item the
#      proofs and fuzz harnesses reach through an included module is
#      still a pub item of the included file)
#  23. Commit-gate self-test (check-commit-gate.sh --self-test: the
#      verdict matrix + the live commit-msg hook rehearsals in a fresh
#      throwaway repository, both hook gates - the shape that exposed
#      the pre-commit defect, so the hook is proven, not assumed)
#  24. Commit trailer gate (check-commit-trailers.sh: a tool
#      vendor's attribution line never rides a commit - the fixture
#      matrix, then the commit scan: the tip, or every commit of the
#      push when the CI lane hands over TRAILER_GATE_RANGE)
#  25. Evidence manifest (check-evidence-manifest.sh: the manifest
#      covers the tree and the generator reproduces it)
#  26. bash -n on every .sh (syntax check)
#  27. TOML syntax (python3 tomllib)
#  28. YAML parse (python3, best-effort; CI carries yamllint)
#  29. Hook self-install (core.hooksPath=.githooks, the commit
#      law and trailer gates go live on the committing machine;
#      skipped in CI)
#  30. Yamllint (.github/**, --strict, repo .yamllint)
#  31. Actionlint (every workflow; defaults - no runner-label
#      allowlist file, this tree rides only hosted 22.04/24.04)
#  32. Codespell (repo .codespellrc vocabulary)
#  33. Markdown lint (markdownlint-cli2, repo .markdownlint.json;
#      CHANGELOG.md stays excluded - frozen keepachangelog history)
#  34. Python lint + format (ruff, repo .ruff.toml; check + format)

set -uo pipefail
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

FAILED_SECTIONS=()

run_gate() {
	local name="$1"; shift
	echo "--- gate: $name"
	if "$@"; then
		return 0
	else
		FAILED_SECTIONS+=("$name")
		return 1
	fi
}

run_gate "headers" bash scripts/gates/check-headers.sh
run_gate "permissions" bash scripts/gates/check-permissions.sh
run_gate "emoji" bash scripts/gates/check-emoji.sh
run_gate "emoji self-test" bash scripts/gates/check-emoji.sh --self-test
run_gate "language" bash scripts/gates/check-language.sh
run_gate "language self-test" bash scripts/gates/check-language.sh --self-test
run_gate "tracked-names" bash scripts/gates/check-tracked-names.sh
run_gate "tracked-names self-test" bash scripts/gates/check-tracked-names.sh --self-test
run_gate "timeout-caps" python3 scripts/gates/check-timeout-caps.py
run_gate "timeout-caps self-test" python3 scripts/gates/check-timeout-caps.py --self-test
run_gate "dep-bans" bash scripts/gates/check-dep-bans.sh
run_gate "name-case" python3 scripts/gates/check-name-case.py
run_gate "src-root" bash scripts/gates/check-src-root.sh
run_gate "loc" bash scripts/gates/check-loc.sh
run_gate "version-sync" bash scripts/gates/check-rust-version-sync.sh
run_gate "version-sync self-test" bash scripts/gates/check-rust-version-sync.sh --self-test
run_gate "signature-assets" bash scripts/gates/check-signature-assets.sh
run_gate "scripts-loc" bash scripts/gates/check-scripts-loc.sh
run_gate "version-parity" bash scripts/gates/check-version-parity.sh
run_gate "readme-prices" bash scripts/gates/check-readme-prices.sh
run_gate "actions-pins" bash scripts/gates/check-actions-pins.sh
run_gate "fuzz-includes" bash scripts/gates/check-fuzz-includes.sh
run_gate "prebuilt-parity" bash scripts/gates/check-prebuilt-parity.sh
run_gate "branding-law" bash scripts/gates/check-branding-law.sh
run_gate "doc-links" bash scripts/gates/check-doc-links.sh
run_gate "scale claims" bash scripts/gates/check-scale-claims.sh
run_gate "harness-refs" python3 scripts/gates/check-harness-refs.py
run_gate "commit-gate self-test" bash scripts/gates/check-commit-gate.sh --self-test
# The trailer gate's wholesale arm behind the commit-msg hook: the
# fixture matrix first, so a gate broken into pass-everything is
# itself a finding, then the commit scan - the tip by default, every
# commit of the push when the CI lane hands over TRAILER_GATE_RANGE.
# Unset, the range argument is omitted rather than defaulted to the
# word HEAD: a bare HEAD listed through rev-list walks the whole
# history where the gate's own default reads the tip alone.
run_gate "commit-trailers" bash -c 'bash scripts/gates/check-commit-trailers.sh --self-test >/dev/null 2>&1 && bash scripts/gates/check-commit-trailers.sh --check ${TRAILER_GATE_RANGE:+"${TRAILER_GATE_RANGE}"}'
run_gate "evidence-manifest" bash scripts/gates/check-evidence-manifest.sh

echo "--- gate: sh-syntax"
SH_FAIL=0
while IFS= read -r -d '' f; do
	bash -n "$f" || { echo "sh-syntax: $f"; SH_FAIL=$((SH_FAIL + 1)); }
done < <(git ls-files -z -- '*.sh' 2>/dev/null)
if [ "$SH_FAIL" -gt 0 ]; then FAILED_SECTIONS+=("sh-syntax"); fi

echo "--- gate: toml"
TOML_FAIL=0
while IFS= read -r -d '' f; do
	python3 -c "import tomllib,sys; tomllib.load(open(sys.argv[1],'rb'))" "$f" || { echo "toml: $f"; TOML_FAIL=$((TOML_FAIL + 1)); }
done < <(git ls-files -z -- '*.toml' 2>/dev/null)
if [ "$TOML_FAIL" -gt 0 ]; then FAILED_SECTIONS+=("toml"); fi

echo "--- gate: yaml (best-effort parse)"
YAML_FAIL=0
if python3 -c "import yaml" 2>/dev/null; then
	while IFS= read -r -d '' f; do
		python3 -c "import yaml,sys; yaml.safe_load(open(sys.argv[1]))" "$f" || { echo "yaml: $f"; YAML_FAIL=$((YAML_FAIL + 1)); }
	done < <(git ls-files -z -- '*.yml' '*.yaml' 2>/dev/null)
fi
if [ "$YAML_FAIL" -gt 0 ]; then FAILED_SECTIONS+=("yaml"); fi

# The external linter seats (the zyntralium gate parity). Every seat
# skips gracefully when its tool is absent - a local machine without
# node never fails on markdownlint - and the CI wholesale seat
# installs every pinned version first, so CI red is always a real
# finding. Nothing here auto-fixes: a red seat names the file, the
# fix is deliberate.

echo "--- gate: yamllint (.github, --strict)"
if command -v yamllint >/dev/null 2>&1; then
	# shellcheck disable=SC2086 # word splitting is intentional for file list
	if yamllint -c .yamllint --strict $(find .github -name '*.yml' -o -name '*.yaml' 2>/dev/null); then
		echo "yamllint: all .github YAML files pass (repo config)"
	else
		FAILED_SECTIONS+=("yamllint")
	fi
else
	echo "yamllint: not installed - skipped (CI installs yamllint==1.38.0)"
fi

echo "--- gate: actionlint"
if command -v actionlint >/dev/null 2>&1; then
	if actionlint .github/workflows/*.yml; then
		echo "actionlint: all workflow files pass"
	else
		FAILED_SECTIONS+=("actionlint")
	fi
else
	echo "actionlint: not installed - skipped (CI installs v1.7.7)"
fi

echo "--- gate: codespell"
if command -v codespell >/dev/null 2>&1; then
	if codespell --config .codespellrc .; then
		echo "codespell: no spelling errors"
	else
		FAILED_SECTIONS+=("codespell")
	fi
else
	echo "codespell: not installed - skipped (CI installs codespell==2.4.3)"
fi

echo "--- gate: markdownlint"
if command -v markdownlint-cli2 >/dev/null 2>&1; then
	if markdownlint-cli2 '**/*.md' '!CHANGELOG.md' '!target/**' '!ebpf/target/**' '!node_modules/**'; then
		echo "markdownlint: all .md files pass (repo .markdownlint.json config)"
	else
		FAILED_SECTIONS+=("markdownlint")
	fi
else
	echo "markdownlint-cli2: not installed - skipped (CI installs v0.18.1)"
fi

echo "--- gate: ruff (lint + format)"
PY_FILES=$(find scripts -name '*.py' -not -path '*/target/*' 2>/dev/null)
if command -v ruff >/dev/null 2>&1; then
	if [ -n "$PY_FILES" ]; then
		if ruff check scripts/ && ruff format --check scripts/; then
			echo "ruff: all python files lint-clean and formatted (.ruff.toml contract)"
		else
			FAILED_SECTIONS+=("ruff")
		fi
	else
		echo "ruff: no .py files found"
	fi
else
	echo "ruff: not installed - skipped (CI installs ruff==0.16.8)"
fi

echo "--- gate: hook self-install"
# The commit-msg hook (the message law and the trailer law) self-installs on
# first run: core.hooksPath=.githooks (the zyntralium template
# shape). A CI checkout skips it - a read-only lane never commits.
if [ -n "${GITHUB_ACTIONS:-}" ]; then
	echo "hook self-install: skipped (a CI lane never commits)"
elif git rev-parse --git-dir >/dev/null 2>&1; then
	current="$(git config core.hooksPath || true)"
	if [ "$current" = ".githooks" ]; then
		echo "hook self-install: already live (core.hooksPath=.githooks)"
	else
		git config core.hooksPath .githooks
		echo "hook self-install: core.hooksPath=.githooks set (the message-law and trailer-law gates are live)"
	fi
else
	echo "hook self-install: no git repository here - skipped"
fi

echo "======================================================="
if [ "${#FAILED_SECTIONS[@]}" -gt 0 ]; then
	echo "gate-keepers: FAILED sections:"
	for s in "${FAILED_SECTIONS[@]}"; do echo "  - $s"; done
	exit 1
fi
echo "gate-keepers: all sections green"
