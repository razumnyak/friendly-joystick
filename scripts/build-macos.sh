#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ "$(uname -s)" != Darwin ]]; then echo 'Build on macOS with Xcode Command Line Tools, CMake and Rust.' >&2; exit 1; fi
for tool in cargo rustup clang swiftc xcrun cmake codesign ditto; do command -v "$tool" >/dev/null || { echo "Missing $tool" >&2; exit 1; }; done
profile=release
case "${1:-}" in --small) profile=release-small;; '') ;; *) echo 'Usage: build-macos.sh [--small]' >&2; exit 1;; esac
arch="$(uname -m)"
case "$arch" in arm64) target=aarch64-apple-darwin;; x86_64) target=x86_64-apple-darwin;; *) echo 'Unsupported architecture' >&2; exit 1;; esac
export MACOSX_DEPLOYMENT_TARGET=13.0
rustup target add "$target"
[[ -f Cargo.lock ]] || cargo generate-lockfile
target_dir="${CARGO_TARGET_DIR:-target}"
export CARGO_TARGET_DIR="$target_dir"
# SDL and the Objective-C bridge use availability checks from the Clang runtime.
cargo rustc --locked -p portable-joy --bin portable_joy --target "$target" --profile "$profile" \
  -- -C default-linker-libraries=yes
app='dist/Portable Joy.app'
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$app/Contents/Frameworks"
# Build the Swift bridge against macOS 15+. Load it only on supported systems.
swift_opt=-O
[[ "$profile" != release-small ]] || swift_opt=-Osize
xcrun --sdk macosx swiftc -swift-version 5 -parse-as-library "$swift_opt" -emit-library \
  -module-cache-path "$target_dir/swift-module-cache" \
  -target "$arch-apple-macos15.0" -sdk "$(xcrun --sdk macosx --show-sdk-path)" \
  native/macos/CoreHIDBridge.swift native/macos/FeedbackStore.swift -o "$app/Contents/Frameworks/libPortableJoyCoreHID.dylib"
cp "$target_dir/$target/$profile/portable_joy" "$app/Contents/MacOS/portable_joy"
cp native/macos/Info.plist "$app/Contents/Info.plist"
# Local ad-hoc signing does not grant restricted entitlements. Supply a real approved identity for distribution.
identity="${PJ_MAC_SIGN_IDENTITY:--}"
args=(--force --sign "$identity")
if [[ "$identity" != '-' ]]; then args+=(--options runtime --timestamp); fi
if [[ -n "${PJ_MAC_ENTITLEMENTS:-}" ]]; then
  [[ "$identity" != '-' ]] || { echo 'Use an approved signing identity with Apple-granted entitlements.' >&2; exit 1; }
  args+=(--entitlements "$PJ_MAC_ENTITLEMENTS")
fi
nested=(--force --sign "$identity")
if [[ "$identity" != '-' ]]; then nested+=(--options runtime --timestamp); fi
codesign "${nested[@]}" "$app/Contents/Frameworks/libPortableJoyCoreHID.dylib"
codesign "${args[@]}" "$app"
codesign --verify --deep --strict "$app"
mkdir -p dist
rm -f "dist/portable-joy-macos-$arch.zip"
ditto -c -k --sequesterRsrc --keepParent "$app" "dist/portable-joy-macos-$arch.zip"
printf '{"profile":"%s","target":"%s","executable_bytes":%s,"bridge_bytes":%s,"archive_bytes":%s}\n' "$profile" "$target" "$(stat -f %z "$app/Contents/MacOS/portable_joy")" "$(stat -f %z "$app/Contents/Frameworks/libPortableJoyCoreHID.dylib")" "$(stat -f %z "dist/portable-joy-macos-$arch.zip")" > dist/build-size.json
echo "Output: $app; experimental virtual HID authorization is not implied by signing."
