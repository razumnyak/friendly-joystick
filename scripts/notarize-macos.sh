#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ "$(uname -s)" != Darwin ]]; then echo 'Run on macOS.' >&2; exit 1; fi
: "${PJ_MAC_NOTARY_PROFILE:?Set PJ_MAC_NOTARY_PROFILE to an existing notarytool keychain profile.}"
app='dist/Portable Joy.app'
[[ -d "$app" ]] || { echo 'Build and sign the app first.' >&2; exit 1; }
codesign --verify --deep --strict "$app"
# Require a real Developer ID Application signature for distribution.
if ! codesign -dv --verbose=4 "$app" 2>&1 | grep -q '^Authority=Developer ID Application:'; then
  echo 'A Developer ID Application signature is required.' >&2; exit 1
fi
arch="$(uname -m)"
archive="dist/portable-joy-macos-$arch.zip"
rm -f "$archive"
ditto -c -k --sequesterRsrc --keepParent "$app" "$archive"
xcrun notarytool submit "$archive" --keychain-profile "$PJ_MAC_NOTARY_PROFILE" --wait
xcrun stapler staple "$app"
xcrun stapler validate "$app"
spctl --assess --type execute --verbose "$app"
rm -f "$archive"
ditto -c -k --sequesterRsrc --keepParent "$app" "$archive"
echo "Notarized archive: $archive"
