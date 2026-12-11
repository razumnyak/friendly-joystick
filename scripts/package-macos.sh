#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
[[ "$(uname -s)" == Darwin ]] || { echo 'Run on macOS.' >&2; exit 1; }
version=0.9.5
arch="$(uname -m)"
case "$arch" in arm64|x86_64) ;; *) echo 'Unsupported architecture' >&2; exit 1;; esac
app='dist/Portable Joy.app'
zip="dist/portable-joy-macos-$arch.zip"
dmg="dist/portable-joy-$version-macos-$arch.dmg"
[[ -d "$app" && -f "$zip" ]] || { echo 'Run build-macos.sh first.' >&2; exit 1; }
[[ ! -e "$dmg" && ! -e "$dmg.sha256" ]] || { echo 'Move existing DMG and checksum before packaging.' >&2; exit 1; }
actual_version="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$app/Contents/Info.plist")"
[[ "$actual_version" == "$version" ]] || { echo 'App version mismatch.' >&2; exit 1; }
codesign --verify --deep --strict "$app"
staging="$(mktemp -d)"
trap 'rm -rf -- "$staging"' EXIT
# Reject a stale binary even if the plist has the requested version.
"$app/Contents/MacOS/portable_joy" --version-report "$staging/version.json"
/usr/bin/plutil -extract version raw "$staging/version.json" | grep -Fxq "$version"
/usr/bin/plutil -extract os raw "$staging/version.json" | grep -Fxq macos
/usr/bin/plutil -extract arch raw "$staging/version.json" | grep -Fxq "${arch/arm64/aarch64}"
rm "$staging/version.json"
# Preserve the signature and bundle metadata. A local DMG is not notarized by this operation.
ditto "$app" "$staging/Portable Joy.app"
ln -s /Applications "$staging/Applications"
hdiutil create -volname 'Portable Joy' -srcfolder "$staging" -format UDZO "$dmg"
hdiutil verify "$dmg"
(cd dist && shasum -a 256 "$(basename "$dmg")" > "$(basename "$dmg").sha256" && shasum -a 256 "$(basename "$zip")" > "$(basename "$zip").sha256")
echo "Package: $dmg (notarization and distribution signing are separate)."
