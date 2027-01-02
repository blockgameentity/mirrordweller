#!/usr/bin/env bash
# Redraws every PNG and ICO from the SVGs in images/brand, for the places that take no SVG.
# Needs resvg and ImageMagick: nix shell nixpkgs#resvg nixpkgs#imagemagick -c packaging/icons.sh
# The app's own mark (assets/icons/mark.svg) and Android's drawables are vectors kept by hand.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

brand=images/brand
icons=crates/gui-rune/assets/icons
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT

draw() { resvg --width "$2" --height "$2" "$brand/$1.svg" "$3"; }

draw mirrordweller 512 "$icons/icon.png"
draw mirrordweller 28 "$icons/tray-28.png"
draw mirrordweller-notify 128 "$icons/icon_notify.png"
draw mirrordweller-notify 28 "$icons/tray-notify-28.png"
draw mirrordweller-macos 1024 packaging/macos/icon.png
draw mirrordweller-ios 1024 packaging/ios/icon.png

sizes=(16 24 32 48 64 256)
for size in "${sizes[@]}"; do draw mirrordweller "$size" "$scratch/$size.png"; done
cd "$scratch"
magick "${sizes[@]/%/.png}" "$root/$icons/icon.ico"
