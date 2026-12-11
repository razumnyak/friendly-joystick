#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
[[ "$(uname -s)" == Darwin ]] || { echo 'Run on macOS.' >&2; exit 1; }
: "${PJ_MAC_SIGN_IDENTITY:?Set the approved Developer ID Application identity.}"
: "${PJ_MAC_NOTARY_PROFILE:?Set the existing notarytool keychain profile.}"
[[ "$PJ_MAC_SIGN_IDENTITY" != '-' ]] || { echo 'Ad-hoc signing is not for distribution.' >&2; exit 1; }
arch="$(uname -m)"
dmg="dist/portable-joy-0.9.5-macos-$arch.dmg"
[[ -f "$dmg" ]] || { echo 'Package the notarized app first.' >&2; exit 1; }
xcrun stapler validate 'dist/Portable Joy.app'
# Work on a new copy so a failed signing or submission does not replace the local package.
release="dist/portable-joy-0.9.5-macos-$arch-distribution.dmg"
[[ ! -e "$release" && ! -e "$release.sha256" ]] || { echo 'Distribution package already exists.' >&2; exit 1; }
tmpdir="$(mktemp -d dist/.notary-XXXXXX)"
trap 'rm -rf -- "$tmpdir"' EXIT
candidate="$tmpdir/$(basename "$release")"
cp "$dmg" "$candidate"
codesign --sign "$PJ_MAC_SIGN_IDENTITY" --timestamp "$candidate"
codesign --verify --verbose "$candidate"
xcrun notarytool submit "$candidate" --keychain-profile "$PJ_MAC_NOTARY_PROFILE" --wait
xcrun stapler staple "$candidate"
xcrun stapler validate "$candidate"
hdiutil verify "$candidate"
# Publish only after the checks. Do not overwrite an existing distribution image.
ln "$candidate" "$release"
(cd dist && shasum -a 256 "$(basename "$release")" > "$(basename "$release").sha256")
echo "Distribution package: $release"
