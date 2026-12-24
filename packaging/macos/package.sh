#!/usr/bin/env bash
# Builds Mirrordweller.app for Intel and Apple silicon and zips it into dist/.
#
#   packaging/macos/package.sh
#
# Needs macOS with Xcode's command line tools and both Darwin Rust targets. The app is signed
# without a certificate: Apple silicon runs nothing unsigned, but only a paid Apple account
# would keep macOS from warning about the download.
set -euo pipefail
cd "$(dirname "$0")/../.."
export MACOSX_DEPLOYMENT_TARGET=${MACOSX_DEPLOYMENT_TARGET:-13.0}

version=$(sed -n 's/^version = "\(.*\)"/\1/p' crates/gui-rune/Cargo.toml | head -n1)
[ -n "$version" ] || { echo "no version in crates/gui-rune/Cargo.toml" >&2; exit 1; }

for target in x86_64-apple-darwin aarch64-apple-darwin; do
  cargo build --locked --release -p mirrordweller --target "$target"
done

app=dist/Mirrordweller.app
contents=$app/Contents
rm -rf "$app"
mkdir -p "$contents"/{MacOS,Resources}
lipo -create -output "$contents/MacOS/mirrordweller" \
  target/{x86_64,aarch64}-apple-darwin/release/mirrordweller
lipo "$contents/MacOS/mirrordweller" -verify_arch x86_64 arm64

cargo run --locked -p mirrordweller-licenses -- --app "$contents/Resources/licenses" \
  --target aarch64-apple-darwin
cp -R LICENSE NOTICE DISCLAIMER.txt LICENSES "$contents/Resources/licenses/"

scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
iconset=$scratch/icon.iconset
mkdir "$iconset"
for size in 16 32 128 256 512; do
  sips -z "$size" "$size" packaging/macos/icon.png --out "$iconset/icon_${size}x$size.png" >/dev/null
  double=$((size * 2))
  sips -z "$double" "$double" packaging/macos/icon.png --out "$iconset/icon_${size}x$size@2x.png" >/dev/null
done
iconutil -c icns -o "$contents/Resources/icon.icns" "$iconset"

cat > "$contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleDisplayName</key>
    <string>Mirrordweller</string>
    <key>CFBundleExecutable</key>
    <string>mirrordweller</string>
    <key>CFBundleIconFile</key>
    <string>icon</string>
    <key>CFBundleIdentifier</key>
    <string>com.vrcx-0.app</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>Mirrordweller</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>$version</string>
    <key>CFBundleVersion</key>
    <string>$version</string>
    <key>CFBundleURLTypes</key>
    <array>
        <dict>
            <key>CFBundleURLName</key>
            <string>com.vrcx-0.app</string>
            <key>CFBundleURLSchemes</key>
            <array>
                <string>vrcx-0</string>
            </array>
        </dict>
    </array>
    <key>LSApplicationCategoryType</key>
    <string>public.app-category.social-networking</string>
    <key>LSMinimumSystemVersion</key>
    <string>$MACOSX_DEPLOYMENT_TARGET</string>
    <key>NSBluetoothAlwaysUsageDescription</key>
    <string>Mirrordweller connects to your heart rate band or watch when you turn on Heart rate in Chatbox.</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSLocalNetworkUsageDescription</key>
    <string>Mirrordweller connects to the recorder you run on your own network.</string>
</dict>
</plist>
EOF
plutil -lint "$contents/Info.plist"

codesign --force --sign - --timestamp=none "$app"
codesign --verify --strict --verbose=2 "$app"

zip=dist/mirrordweller-$version-macos-universal.zip
rm -f "$zip"
# Unlike zip, ditto keeps the signature and permissions as they are.
ditto -c -k --keepParent "$app" "$zip"
echo "$zip"
