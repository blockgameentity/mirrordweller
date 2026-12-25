#!/usr/bin/env bash
# Builds an unsigned Mirrordweller .ipa for iPhones and iPads into dist/.
#
#   packaging/ios/package.sh
#
# Needs macOS with Xcode, jq and the aarch64-apple-ios Rust target. The desktop program is the
# app: on iOS Rune starts it as a UIKit app. Rune's own scripts/ios-app makes the bundle.
#
# Without a paid Apple account the .ipa cannot be signed for others. AltStore, SideStore and
# Sideloadly sign it with the Apple ID of whoever installs it.
set -euo pipefail
cd "$(dirname "$0")/../.."
root=$PWD
export IPHONEOS_DEPLOYMENT_TARGET=${IPHONEOS_DEPLOYMENT_TARGET:-15.0}
target=aarch64-apple-ios

version=$(sed -n 's/^version = "\(.*\)"/\1/p' crates/gui-rune/Cargo.toml | head -n1)
[ -n "$version" ] || { echo "no version in crates/gui-rune/Cargo.toml" >&2; exit 1; }

cargo build --locked --release -p mirrordweller --target "$target"

rune=$(cargo metadata --format-version 1 --locked |
  jq -r '.packages[] | select(.name == "rune" and (.source // "" | startswith("git+"))) | .manifest_path')
ios_app=$(dirname "$rune")/../../scripts/ios-app
[ -x "$ios_app" ] || { echo "Rune's scripts/ios-app is missing: $ios_app" >&2; exit 1; }

out=target/ios
"$ios_app" --package mirrordweller --bin mirrordweller \
  --binary "$root/target/$target/release/mirrordweller" --target device --release \
  --name Mirrordweller --display-name Mirrordweller --bundle-id com.vrcx-0.app \
  --version "$version" --build-number "${GITHUB_RUN_NUMBER:-1}" \
  --deployment-target "$IPHONEOS_DEPLOYMENT_TARGET" \
  --icon "$root/packaging/ios/icon.png" --out "$root/$out" --no-sign

app=$out/Mirrordweller.app
plist=$app/Info.plist
/usr/libexec/PlistBuddy \
  -c 'Add :CFBundleURLTypes array' \
  -c 'Add :CFBundleURLTypes:0 dict' \
  -c 'Add :CFBundleURLTypes:0:CFBundleURLName string com.vrcx-0.app' \
  -c 'Add :CFBundleURLTypes:0:CFBundleURLSchemes array' \
  -c 'Add :CFBundleURLTypes:0:CFBundleURLSchemes:0 string vrcx-0' \
  -c 'Add :NSLocalNetworkUsageDescription string Mirrordweller connects to the recorder you run on your own network.' \
  "$plist"
plutil -lint "$plist"
lipo "$app/mirrordweller" -verify_arch arm64
vtool -show-build "$app/mirrordweller" | grep -q 'platform IOS$'

# The About page looks for the notices beside the program.
cargo run --locked -p mirrordweller-licenses -- --app "$app/licenses" --target "$target"
cp -R LICENSE NOTICE DISCLAIMER.txt LICENSES "$app/licenses/"

# An .ipa is a zip with the app in a folder called Payload.
staging=$(mktemp -d)
trap 'rm -rf "$staging"' EXIT
mkdir -p "$staging/Payload" dist
cp -R "$app" "$staging/Payload/"
ipa=$root/dist/mirrordweller-$version-ios-unsigned.ipa
rm -f "$ipa"
(cd "$staging" && zip -q -r -y "$ipa" Payload)
# What the AltStore source repeats from the app (packaging/ios/altstore.sh).
plutil -convert json -o dist/ios-info.json "$plist"
echo "$ipa"
