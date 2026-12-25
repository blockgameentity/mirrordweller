#!/usr/bin/env bash
# Builds a signed Mirrordweller APK into dist/, without Gradle.
#
#   nix develop .#android -c packaging/android/package.sh [arm64-v8a|x86_64] [--debug]
#
# The first argument is the phone's ABI: arm64-v8a (the default) for phones, x86_64 for the
# emulator. The APK is signed with your own key when these are set, so that it installs over an
# earlier one signed with the same key:
#
#   ANDROID_KEYSTORE            the keystore file
#   ANDROID_KEY_ALIAS           the key's name in it
#   ANDROID_KEYSTORE_PASSWORD   the keystore's password
#   ANDROID_KEY_PASSWORD        the key's password, if it is another one
#
# Without them it is signed with a debug key made once in ~/.android.
set -euo pipefail
cd "$(dirname "$0")/../.."
root=$PWD

abi=arm64-v8a
profile=release
for arg in "$@"; do
  case "$arg" in
    arm64-v8a | x86_64) abi=$arg ;;
    --debug) profile=debug ;;
    *) sed -n '2,15p' "$0"; exit 2 ;;
  esac
done
case "$abi" in
  arm64-v8a) target=aarch64-linux-android ;;
  x86_64) target=x86_64-linux-android ;;
esac

sdk=${ANDROID_HOME:?run this in \`nix develop .#android\`}
ndk=${ANDROID_NDK_LATEST_HOME:?run this in \`nix develop .#android\`}
if [ -n "${ANDROID_KEYSTORE:-}" ]; then
  # Before the long build rather than after it.
  : "${ANDROID_KEY_ALIAS:?is needed with ANDROID_KEYSTORE}" "${ANDROID_KEYSTORE_PASSWORD:?is needed with ANDROID_KEYSTORE}"
  [ -f "$ANDROID_KEYSTORE" ] || { echo "no keystore at $ANDROID_KEYSTORE" >&2; exit 1; }
fi

# Also minSdkVersion in the manifest.
MIN_API=26
clang=$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin
env_target=${target//-/_}
export "CC_$env_target=$clang/$target$MIN_API-clang"
export "CXX_$env_target=$clang/$target$MIN_API-clang++"
export "AR_$env_target=$clang/llvm-ar"
export "CARGO_TARGET_${env_target^^}_LINKER=$clang/$target$MIN_API-clang"
export ANDROID_NDK_ROOT=$ndk ANDROID_NDK_HOME=$ndk

version=$(sed -n 's/^version = "\(.*\)"/\1/p' crates/gui-rune/Cargo.toml | head -n1)
[ -n "$version" ] || { echo "no version in crates/gui-rune/Cargo.toml" >&2; exit 1; }
# Android installs an update only over a lower code: the commit's age in minutes always grows.
version_code=$(($(git log -1 --format=%ct) / 60))

build=(--locked --target "$target" -p mirrordweller-android)
if [ "$profile" = release ]; then build+=(--release); fi
cargo build "${build[@]}"
library=${CARGO_TARGET_DIR:-$root/target}/$target/$profile/libmirrordweller_android.so

out=${CARGO_TARGET_DIR:-$root/target}/android-apk/$abi-$profile
rm -rf "$out"
mkdir -p "$out"/{dex,assets,apk/lib/"$abi"} dist
cargo run --locked -p mirrordweller-licenses -- --app "$out/assets/licenses" --target "$target"
cp LICENSE NOTICE DISCLAIMER.txt "$out/assets/licenses/"
cp -r LICENSES "$out/assets/licenses/"

# Rune's half of the app, from the checkout Cargo built against.
rune=$(cargo metadata --format-version 1 --locked |
  jq -r '.packages[] | select(.name == "rune" and (.source // "" | startswith("git+"))) | .manifest_path')
app=crates/android/android
tools=$(printf '%s\n' "$sdk"/build-tools/* | sort -V | tail -n1)
android=$(printf '%s\n' "$sdk"/platforms/android-* | sort -V | tail -n1)/android.jar
kotlin=$(dirname "$(dirname "$(readlink -f "$(command -v kotlinc)")")")
stdlib=$(find "$kotlin" -name kotlin-stdlib.jar | head -n1)
[ -n "$stdlib" ] || { echo "kotlin-stdlib.jar was not found under $kotlin" >&2; exit 1; }

find "$(dirname "$rune")/android/src/main/java" "$app/src/main/java" -name '*.kt' -print0 |
  xargs -0 kotlinc -cp "$android" -jvm-target 11 -nowarn -d "$out/classes.jar"
# It warns at length about any Kotlin newer than itself, which changes nothing in the app.
"$tools/d8" --release --lib "$android" --min-api "$MIN_API" --output "$out/dex" "$out/classes.jar" "$stdlib" \
  > "$out/d8.log" 2>&1 || { cat "$out/d8.log" >&2; exit 1; }

"$tools/aapt2" compile --dir "$app/res" -o "$out/resources.zip"
link=(-I "$android" --manifest "$app/AndroidManifest.xml" -A "$out/assets"
  --version-name "$version" --version-code "$version_code")
if [ "$profile" = debug ]; then link+=(--debug-mode); fi
"$tools/aapt2" link "${link[@]}" "$out/resources.zip" -o "$out/unaligned.apk"

cp "$out"/dex/*.dex "$out/apk/"
cp "$library" "$out/apk/lib/$abi/"
(cd "$out/apk" && zip -q -r ../unaligned.apk .)
"$tools/zipalign" -f -p 4 "$out/unaligned.apk" "$out/aligned.apk"

apk=dist/mirrordweller-$version-android-$abi.apk
if [ -n "${ANDROID_KEYSTORE:-}" ]; then
  # The passwords go through the environment, never the command line.
  export ANDROID_KEYSTORE_PASSWORD
  export ANDROID_KEY_PASSWORD=${ANDROID_KEY_PASSWORD:-$ANDROID_KEYSTORE_PASSWORD}
  sign=(--ks "$ANDROID_KEYSTORE" --ks-key-alias "$ANDROID_KEY_ALIAS"
    --ks-pass env:ANDROID_KEYSTORE_PASSWORD --key-pass env:ANDROID_KEY_PASSWORD)
else
  keystore=${ANDROID_DEBUG_KEYSTORE:-$HOME/.android/mirrordweller-debug.keystore}
  if [ ! -f "$keystore" ]; then
    mkdir -p "$(dirname "$keystore")"
    keytool -genkeypair -noprompt -keystore "$keystore" -storepass android -keypass android \
      -alias debug -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Mirrordweller debug"
  fi
  sign=(--ks "$keystore" --ks-pass pass:android)
fi
"$tools/apksigner" sign "${sign[@]}" --out "$apk" "$out/aligned.apk"
"$tools/apksigner" verify --min-sdk-version "$MIN_API" "$apk"
echo "$apk"
