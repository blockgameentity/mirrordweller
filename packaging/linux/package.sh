#!/usr/bin/env bash
# Builds a Mirrordweller AppImage into dist/.
#
#   packaging/linux/package.sh [x86_64|aarch64]
#
# Needs appimagetool (or its path in APPIMAGETOOL) and, for the other architecture, its C
# compiler and D-Bus headers. The glibc of the system it is built on is the oldest the
# AppImage runs with.
set -euo pipefail
cd "$(dirname "$0")/../.."
root=$PWD
id=com.vrcx-0.app
icons=crates/gui-rune/assets/icons

arch=${1:-$(uname -m)}
case "$arch" in
  x86_64 | aarch64) target=$arch-unknown-linux-gnu ;;
  *) echo "unknown architecture: $arch" >&2; exit 2 ;;
esac
appimagetool=$(command -v "${APPIMAGETOOL:-appimagetool}") ||
  { echo "install appimagetool or set APPIMAGETOOL to it" >&2; exit 1; }

version=$(sed -n 's/^version = "\(.*\)"/\1/p' crates/gui-rune/Cargo.toml | head -n1)
[ -n "$version" ] || { echo "no version in crates/gui-rune/Cargo.toml" >&2; exit 1; }

if [ "$arch" = aarch64 ] && [ "$(uname -m)" != aarch64 ]; then
  # Debian and Ubuntu's names for the cross compiler and its libraries.
  export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc
  export CC_aarch64_unknown_linux_gnu=aarch64-linux-gnu-gcc
  export CXX_aarch64_unknown_linux_gnu=aarch64-linux-gnu-g++
  export AR_aarch64_unknown_linux_gnu=aarch64-linux-gnu-ar
  export PKG_CONFIG_ALLOW_CROSS=1
  export PKG_CONFIG_LIBDIR_aarch64_unknown_linux_gnu=/usr/lib/aarch64-linux-gnu/pkgconfig
fi
cargo build --locked --release -p mirrordweller --target "$target"

mkdir -p dist
staging=$(mktemp -d "$root/dist/.appimage-XXXXXX")
trap 'rm -rf "$staging"' EXIT
appdir=$staging/Mirrordweller.AppDir
share=$appdir/usr/share
install -Dm755 "${CARGO_TARGET_DIR:-target}/$target/release/mirrordweller" "$appdir/usr/bin/mirrordweller"
install -Dm644 "packaging/linux/$id.desktop" "$share/applications/$id.desktop"
install -Dm644 packaging/linux/com.vrcx_0.app.metainfo.xml "$share/metainfo/com.vrcx_0.app.metainfo.xml"
install -Dm644 images/brand/mirrordweller.svg "$share/icons/hicolor/scalable/apps/$id.svg"
install -Dm644 "$icons/icon.png" "$share/icons/hicolor/512x512/apps/$id.png"
# The About page looks for the notices here.
cargo run --locked -p mirrordweller-licenses -- --app "$share/mirrordweller/licenses" --target "$target"
cp -r LICENSE NOTICE DISCLAIMER.txt LICENSES "$share/mirrordweller/licenses/"

ln -s usr/bin/mirrordweller "$appdir/AppRun"
ln -s "usr/share/applications/$id.desktop" "$appdir/$id.desktop"
ln -s "usr/share/icons/hicolor/512x512/apps/$id.png" "$appdir/$id.png"
ln -s "$id.png" "$appdir/.DirIcon"

image=mirrordweller-$version-linux-$arch.AppImage
# It checks only the older name of the metadata file.
ARCH=$arch VERSION=$version "$appimagetool" --no-appstream "$appdir" "$staging/$image"
mv "$staging/$image" "dist/$image"
echo "dist/$image"
