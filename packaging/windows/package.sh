#!/usr/bin/env bash
# Builds the Windows app on Linux and packs an installer and a portable zip into dist/.
#
#   nix develop .#windows -c packaging/windows/package.sh
set -euo pipefail
cd "$(dirname "$0")/../.."
root=$PWD
target=x86_64-pc-windows-gnu

version=$(sed -n 's/^version = "\(.*\)"/\1/p' crates/gui-rune/Cargo.toml | head -n1)
[ -n "$version" ] || { echo "no version in crates/gui-rune/Cargo.toml" >&2; exit 1; }

cargo build --locked --release -p mirrordweller --target "$target"

mkdir -p dist
staging=$(mktemp -d "$root/dist/.windows-XXXXXX")
trap 'rm -rf "$staging"' EXIT
files=$staging/Mirrordweller
mkdir "$files"
cp "${CARGO_TARGET_DIR:-target}/$target/release/mirrordweller.exe" README.md "$files/"
# The About page looks for the notices beside the program.
cargo run --locked -p mirrordweller-licenses -- --app "$files/licenses" --target "$target"
cp -r LICENSE NOTICE DISCLAIMER.txt LICENSES "$files/licenses/"

name=dist/mirrordweller-$version-windows-x86_64
rm -f "$name"-{setup.exe,portable.zip}
# VIProductVersion wants four numbers.
makensis -V2 -DVERSION="$version" -DVERSION_4="${version%%-*}.0" -DFILES="$files" \
  -DICON="$root/crates/gui-rune/assets/icons/icon.ico" -DOUT="$root/$name-setup.exe" \
  packaging/windows/mirrordweller.nsi
(cd "$staging" && zip -q -r "$root/$name-portable.zip" Mirrordweller)
ls -l "$name"-{setup.exe,portable.zip}
