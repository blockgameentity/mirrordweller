# Packaging

Each script builds one kind of download into `dist/`. The version is the one in
`crates/gui-rune/Cargo.toml`.

| System  | Command                                                                   | Makes                                            |
| ------- | ------------------------------------------------------------------------- | ------------------------------------------------ |
| Linux   | `packaging/linux/package.sh [x86_64\|aarch64]`                            | An AppImage                                      |
| Windows | `nix develop .#windows -c packaging/windows/package.sh`                   | An installer and a portable zip, built on Linux  |
| Android | `nix develop .#android -c packaging/android/package.sh [arm64-v8a\|x86_64]` | An APK                                           |
| macOS   | `packaging/macos/package.sh`                                              | A zipped app for Intel and Apple silicon         |
| iOS     | `packaging/ios/package.sh`                                                | An unsigned `.ipa`                               |

macOS and iOS need a Mac with Xcode. `packaging/linux/setup-ubuntu.sh` installs what the AppImage
needs in an `ubuntu:24.04` container.

## Nightly builds

A push to the `nightly` branch runs [`nightly.yml`](../.github/workflows/nightly.yml): it builds
everything above and publishes it as a pre-release called `nightly-<date>-<commit>`. The newest 14
are kept. If a system fails to build, the others are still published and the notes name what is
missing.

```bash
git push origin master:nightly
```

It runs on self-hosted machines with the labels `ci-mirrordweller-x64` (Linux) and
`ci-mirrordweller-macos-x64`.

## Android

Android installs an update only if it is signed with the same key as the installed app. Make a key
once, keep a copy of it somewhere safe, and add it to the repository's Actions secrets:

```bash
keytool -genkeypair -keystore mirrordweller.keystore -alias mirrordweller \
  -keyalg RSA -keysize 4096 -validity 10000 -dname "CN=Mirrordweller"
base64 -w0 mirrordweller.keystore
```

| Secret                      | Value                                              |
| --------------------------- | -------------------------------------------------- |
| `ANDROID_KEYSTORE_BASE64`   | The output of `base64`                             |
| `ANDROID_KEY_ALIAS`         | `mirrordweller`                                    |
| `ANDROID_KEYSTORE_PASSWORD` | The keystore's password                            |
| `ANDROID_KEY_PASSWORD`      | Only if the key has a password of its own          |

Without them each nightly is signed with a new key and has to be uninstalled, with its data, before
the next one.

The app is `crates/android`: a library that Rune's Android view loads, and a little Kotlin for
notifications and TLS. `android/src/main/java/org/rustls/platformverifier` is
[third-party code](../crates/android/android/src/main/java/org/rustls/platformverifier/README.md).

## iOS

The `.ipa` has no signature, because that takes a paid Apple account. AltStore, SideStore and
Sideloadly sign it with your own Apple ID and install it. Add this source to AltStore or SideStore
to get updates:

```
https://raw.githubusercontent.com/blockgameentity/mirrordweller/altstore/altstore.json
```

The nightly workflow writes that file to the `altstore` branch.
