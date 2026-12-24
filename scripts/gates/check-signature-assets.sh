#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2025-2026 rezky_nightky (oxyzenQ)
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-Commercial
# OS: Linux only - zyclanium is a Linux eBPF tool; no other OS is supported.
#
# SIGNATURE ASSETS GUARD (the release verification contract's
# foundation, the zyntralium check-signature-assets shape)
#
# The GPG lane ships exactly two assets: the maintainer public
# key (armored, named for its key id) and the pinned fingerprint
# (40 uppercase hex, one line). Everything else that names the
# maintainer key - the package lane's signing fallback, the
# release verification doc - must name the SAME key id. A drift
# between the asset, the pin, and the surfaces that reference
# them fails here: a release verified against the wrong key is
# worse than no verification.

set -euo pipefail
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_ROOT"

BAD=0

FPR_FILE="assets/gpg/pinned-maintainer-fpr.txt"
KEY_GLOB="assets/gpg/maintainer-*.asc"

[ -f "$FPR_FILE" ] || { echo "signature-assets: FAIL - $FPR_FILE missing"; exit 1; }
FPR="$(tr -d '[:space:]' <"$FPR_FILE")"

# the pin: exactly 40 uppercase hex characters
if ! grep -qE '^[0-9A-F]{40}$' <<<"$FPR"; then
	echo "signature-assets: FAIL - the pin must be 40 uppercase hex characters (got: ${FPR})"
	BAD=$((BAD + 1))
fi

# the key asset: exists, named for the pin's own key id, carries an
# armored public key block (the owner's provenance notes may ride
# above the block - gpg scans for it), and the block PARSES with
# its primary fingerprint equal to the pin
KEYS=$(ls $KEY_GLOB 2>/dev/null || true)
[ -n "$KEYS" ] || { echo "signature-assets: FAIL - no $KEY_GLOB"; exit 1; }
KEYID="${FPR: -16}"
for key in $KEYS; do
	case "$key" in
	*maintainer-"$KEYID".asc) ;;
	*)
		echo "signature-assets: FAIL - $key is not named for the pinned key id $KEYID"
		BAD=$((BAD + 1))
		;;
	esac
	if ! grep -q 'BEGIN PGP PUBLIC KEY BLOCK' "$key"; then
		echo "signature-assets: FAIL - $key carries no armored public key block"
		BAD=$((BAD + 1))
	fi
	if command -v gpg >/dev/null 2>&1; then
		if ! gpg --show-keys --with-fingerprint "$key" 2>/dev/null |
			tr -d ' ' | grep -q "^$FPR\$"; then
			echo "signature-assets: FAIL - $key's block does not parse to the pinned fingerprint"
			BAD=$((BAD + 1))
		fi
	else
		echo "signature-assets: SKIP - gpg not present, the block's fingerprint was not parsed"
	fi
done

# every surface that names the maintainer key id names THE pinned
# one (the package lane's signing hint, the verification recipe)
while IFS= read -r -d '' f; do
	while IFS= read -r id; do
		[ "$id" = "$KEYID" ] || {
			echo "signature-assets: $f names key id '$id' but the pin says '$KEYID'"
			BAD=$((BAD + 1))
		}
	done < <(grep -hoE '\b[0-9A-F]{16}\b' "$f" | sort -u || true)
done < <(git ls-files -z -- 'scripts/release/*.sh' 'docs/VERIFY_RELEASE.md' 2>/dev/null)

if [ "$BAD" -gt 0 ]; then
	echo "signature-assets: $BAD violation(s)"
	exit 1
fi
echo "signature-assets: ok (pin $KEYID, the armored key, every surface agrees)"
