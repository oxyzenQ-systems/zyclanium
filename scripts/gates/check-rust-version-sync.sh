#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# TOOLCHAIN PIN SYNC GUARD (the RULES.md rust-toolchain-pin law)
#
# The sources of truth: rust-toolchain.toml (the stable pin) and
# ebpf/rust-toolchain.toml (the dated nightly pin). Every other
# file that names a pin - the workflows that install a toolchain,
# the package lane's manifest and build recipe, the bootstrap and
# uninstall scripts, the docs - must name THE SAME pin. A version
# edited in one place and forgotten in another fails here.
#
# The minimum is the default (the owner's law): Cargo.toml's
# rust-version is the floor cargo enforces, rust-toolchain.toml's
# channel is the toolchain every lane builds with, and the two must
# be one X.Y.Z. A floor below the default is a minimum no lane ever
# builds; a floor above it is a build that refuses its own pin.
# Until night-cybermaster-3 this gate never read rust-version: a
# bump that moved every other row and forgot the floor passed here.
#
# Usage:
#   check-rust-version-sync.sh              # judge this tree
#   check-rust-version-sync.sh --self-test  # the verdict matrix over a
#                                            # throwaway tree: a copy of
#                                            # this gate judges fixtures

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_ROOT"

# ── self-test mode ─────────────────────────────────────────────────
# The gate judges the tree it sits in, so the test builds a
# throwaway tree, seats a copy of this gate in it and walks the
# verdict matrix: the consistent tree is accepted, every drifted
# row is refused by name. Fixtures only - no network, no toolchain.
self_test() {
	local pass=0 fail=0 repo gate stable nightly wrong_stable wrong_nightly
	# the scratch dir is script-global: the EXIT trap fires after
	# this function returned, where a `local` would be out of scope
	SELFTEST_TMP="$(mktemp -d)"
	trap 'rm -rf "${SELFTEST_TMP}"' EXIT
	repo="${SELFTEST_TMP}/tree"
	gate="${repo}/scripts/gates/$(basename "${BASH_SOURCE[0]}")"
	mkdir -p "${repo}/scripts/gates" "${repo}/scripts/release" \
		"${repo}/ebpf" "${repo}/.github/workflows" "${repo}/docs"
	cp "${BASH_SOURCE[0]}" "${gate}"
	git -C "${repo}" init -q

	# The fixture names the REAL pins, read from the tree this gate
	# ships in, so a bump moves the fixture with the tree. The wrong
	# values are derived at run time and never written as dated
	# literals: this gate scans itself like any other script, and a
	# literal wrong pin in its own source would fail its own gate.
	stable="$(sed -n 's/^channel = "\(.*\)"$/\1/p' rust-toolchain.toml | head -1)"
	nightly="$(sed -n 's/^channel = "\(.*\)"$/\1/p' ebpf/rust-toolchain.toml | head -1)"
	[ -n "$stable" ] && [ -n "$nightly" ] || {
		echo "version-sync self-test: cannot read the real pins from the tree" >&2
		exit 1
	}
	wrong_stable="${stable}.1"
	wrong_nightly="$(printf '%s\n' "$nightly" | sed 's/^nightly-[0-9][0-9][0-9][0-9]-/nightly-9999-/')"
	[ "$wrong_stable" != "$stable" ] && [ "$wrong_nightly" != "$nightly" ] || {
		echo "version-sync self-test: the derived wrong pins collide with the real ones" >&2
		exit 1
	}

	fixture() { # the consistent tree: every row names both pins
		printf '[toolchain]\nchannel = "%s"\n' "$stable" >"${repo}/rust-toolchain.toml"
		printf '[toolchain]\nchannel = "%s"\n' "$nightly" >"${repo}/ebpf/rust-toolchain.toml"
		printf '[package]\nname = "fixture"\nrust-version = "%s"\n' "$stable" >"${repo}/Cargo.toml"
		printf 'toolchain_user = "%s"\ntoolchain_ebpf = "%s"\n' "$stable" "$nightly" \
			>"${repo}/scripts/release/package-release.sh"
		printf '          toolchain: "%s"\n' "$stable" >"${repo}/.github/workflows/ci.yml"
		printf 'the dated nightly is %s\n' "$nightly" >"${repo}/docs/RULES.md"
		git -C "${repo}" add -A
	}

	t() { # t <expect:ok|refused> <name> <fixture path> <sed expression, or - for none> [the verdict must name]
		local expect="$1" name="$2" file="$3" expr="$4" must="${5:-}"
		local out got
		fixture
		[ "${expr}" = "-" ] || sed -i "${expr}" "${repo}/${file}"
		if out="$(bash "${gate}" 2>&1)"; then got=ok; else got=refused; fi
		if [ "${got}" != "${expect}" ]; then
			echo "  [FAIL] ${name} (expected ${expect}, got ${got}): ${out}"
			fail=$((fail + 1))
			return
		fi
		if [ -n "${must}" ] && ! printf '%s' "${out}" | grep -qF "${must}"; then
			echo "  [FAIL] ${name} (verdict ${got}, but the output does not name '${must}'): ${out}"
			fail=$((fail + 1))
			return
		fi
		echo "  [PASS] ${name}"
		pass=$((pass + 1))
	}

	t ok "every row names the pins" rust-toolchain.toml -
	t refused "rust-version below or above the stable pin" Cargo.toml "s/^rust-version = \"${stable}\"/rust-version = \"${wrong_stable}\"/" "rust-version"
	t refused "rust-version row missing" Cargo.toml '/^rust-version = /d' "rust-version"
	t refused "a workflow pins another stable" .github/workflows/ci.yml "s/toolchain: \"${stable}\"/toolchain: \"${wrong_stable}\"/" "ci.yml"
	t refused "the package manifest lags the stable pin" scripts/release/package-release.sh "s/toolchain_user = \"${stable}\"/toolchain_user = \"${wrong_stable}\"/" "package-release.sh"
	t refused "the package manifest lags the dated nightly" scripts/release/package-release.sh "s/toolchain_ebpf = \"${nightly}\"/toolchain_ebpf = \"${wrong_nightly}\"/" "package-release.sh"
	t refused "a doc names another dated nightly" docs/RULES.md "s/${nightly}/${wrong_nightly}/" "RULES.md"
	t refused "the stable pin is unreadable" rust-toolchain.toml '/^channel = /d' "cannot read the stable pin"

	echo "version-sync self-test: ${pass} passed, ${fail} failed (8 verdict cases over a throwaway tree)"
	[ "${fail}" -eq 0 ]
}

case "${1:-}" in
--self-test)
	self_test
	exit $?
	;;
-h | --help)
	sed -n '/^# Usage:/,/^$/p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
	exit 0
	;;
esac

STABLE="$(sed -n 's/^channel = "\(.*\)"$/\1/p' rust-toolchain.toml | head -1)"
NIGHTLY="$(sed -n 's/^channel = "\(.*\)"$/\1/p' ebpf/rust-toolchain.toml | head -1)"

[ -n "$STABLE" ] || { echo "version-sync: FAIL - cannot read the stable pin from rust-toolchain.toml" >&2; exit 1; }
[ -n "$NIGHTLY" ] || { echo "version-sync: FAIL - cannot read the nightly pin from ebpf/rust-toolchain.toml" >&2; exit 1; }

BAD=0

# the minimum is the default: the root manifest's floor must be
# the stable pin itself, not merely "at least" some older release
if ! grep -q "^rust-version = \"${STABLE}\"" Cargo.toml; then
	echo "version-sync: Cargo.toml rust-version is not '${STABLE}' (the minimum must equal the default pin)"
	BAD=$((BAD + 1))
fi

# every stable-pin occurrence outside the toolchain files must be
# the pinned stable; every nightly-dated occurrence must be the
# pinned nightly (the dated form nightlies-YYYY-MM-DD is the
# nightly contract: undated nightly is an unbuildable pin)
while IFS= read -r -d '' f; do
	# the stable pin, quoted in workflows or written in prose
	while IFS= read -r v; do
		[ "$v" = "$STABLE" ] || {
			echo "version-sync: $f pins stable '$v' but rust-toolchain.toml says '$STABLE'"
			BAD=$((BAD + 1))
		}
	done < <(grep -hoE 'toolchain: "[0-9.]+"' "$f" | sed 's/toolchain: "//; s/"//' || true)
	# any dated nightly mention
	while IFS= read -r v; do
		[ "$v" = "$NIGHTLY" ] || {
			echo "version-sync: $f pins nightly '$v' but ebpf/rust-toolchain.toml says '$NIGHTLY'"
			BAD=$((BAD + 1))
		}
	done < <(grep -hoE 'nightly-[0-9]{4}-[0-9]{2}-[0-9]{2}' "$f" | sort -u || true)
done < <(git ls-files -z -- '.github/workflows/*.yml' 'scripts/*.sh' 'scripts/**/*.sh' 'scripts/*.py' 'scripts/**/*.py' 'docs/*.md' 2>/dev/null)

# the package manifest's toolchain rows are pins by name: they
# must carry the exact pins, or the provenance record lies
if ! grep -q "toolchain_user = \"$STABLE\"" scripts/release/package-release.sh; then
	echo "version-sync: package-release.sh manifest does not carry the stable pin '$STABLE'"
	BAD=$((BAD + 1))
fi
if ! grep -q "toolchain_ebpf = \"$NIGHTLY\"" scripts/release/package-release.sh; then
	echo "version-sync: package-release.sh manifest does not carry the nightly pin '$NIGHTLY'"
	BAD=$((BAD + 1))
fi

if [ "$BAD" -gt 0 ]; then
	echo "version-sync: $BAD violation(s)"
	exit 1
fi
echo "version-sync: ok (stable $STABLE - the minimum and the default - ebpf $NIGHTLY, everywhere)"
