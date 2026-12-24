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

set -euo pipefail
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_ROOT"

STABLE="$(sed -n 's/^channel = "\(.*\)"$/\1/p' rust-toolchain.toml | head -1)"
NIGHTLY="$(sed -n 's/^channel = "\(.*\)"$/\1/p' ebpf/rust-toolchain.toml | head -1)"

[ -n "$STABLE" ] || { echo "version-sync: FAIL - cannot read the stable pin from rust-toolchain.toml" >&2; exit 1; }
[ -n "$NIGHTLY" ] || { echo "version-sync: FAIL - cannot read the nightly pin from ebpf/rust-toolchain.toml" >&2; exit 1; }

BAD=0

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
echo "version-sync: ok (stable $STABLE, ebpf $NIGHTLY, everywhere)"
